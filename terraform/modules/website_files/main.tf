# Uploads website files into an existing bucket that another project owns, then
# invalidates its CloudFront cache so the changes are served straight away.
# (website_s3_bucket creates its own bucket; this only manages the files.)

terraform {
  required_providers {
    aws = {
      source = "hashicorp/aws"
    }
  }
}

module "template_files" {
  # Calculates the content_type of each file.
  # https://registry.terraform.io/modules/hashicorp/dir/template/latest
  source   = "hashicorp/dir/template"
  base_dir = var.source_folder
}

locals {
  # Bucket key => file, after renames, skipping excluded and generated files
  files = {
    for path, file in module.template_files.files :
    lookup(var.renames, path, path) => file
    if !contains(var.exclude, path) && !contains(keys(var.generated_files), lookup(var.renames, path, path))
  }

  all_keys = concat(keys(local.files), keys(var.generated_files))

  # One invalidation path per folder (a wildcard counts as a single path), or the file itself at the root
  invalidation_paths = distinct([
    for key in local.all_keys : length(split("/", key)) > 1 ? "/${dirname(key)}/*" : "/${key}"
  ])
}

resource "aws_s3_object" "files" {
  for_each     = local.files
  bucket       = var.bucket_name
  key          = each.key
  content_type = each.value.content_type
  source       = each.value.source_path
  content      = each.value.content
  etag         = each.value.digests.md5
}

resource "aws_s3_object" "generated_files" {
  for_each     = var.generated_files
  bucket       = var.bucket_name
  key          = each.key
  content      = each.value
  content_type = endswith(each.key, ".js") ? "text/javascript" : "text/plain"
  etag         = md5(each.value)
  # Config changes whenever an environment is rebuilt, so browsers must revalidate it
  cache_control = "no-cache"
}

resource "terraform_data" "invalidate_cache" {
  # Re-runs whenever any uploaded file changes. Needs the aws CLI wherever terraform runs.
  triggers_replace = sha256(jsonencode(merge(
    # Content and headers: CloudFront caches both, so a header-only change needs an invalidation too
    { for key, object in aws_s3_object.files : key => [object.etag, object.cache_control] },
    { for key, object in aws_s3_object.generated_files : key => [object.etag, object.cache_control] },
  )))

  provisioner "local-exec" {
    command = "aws cloudfront create-invalidation --distribution-id ${var.cloudfront_distribution_id} --paths ${join(" ", [for path in local.invalidation_paths : "'${path}'"])}"
  }
}
