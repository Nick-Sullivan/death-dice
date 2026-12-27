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
    "${var.key_prefix}${lookup(var.renames, path, path)}" => file
    if !contains(var.exclude, path)
    && !anytrue([for folder in var.exclude_folders : startswith(path, "${folder}/")])
    && !contains(keys(var.generated_files), lookup(var.renames, path, path))
  }

  # Browsers must check the page and its code for a newer version on every load (a 304 when there
  # isn't one). Without this header they guess, and the app shows the old site for hours after a
  # deploy, or a mix of old and new files. Images and fonts rarely change, so they're left alone.
  cache_control = {
    for key, file in local.files : key => "no-cache"
    if can(regex("\\.(html|js|mjs|css|json)$", key))
  }

  generated_files = { for path, content in var.generated_files : "${var.key_prefix}${path}" => content }

  all_keys = concat(keys(local.files), keys(local.generated_files))

  # One invalidation path per folder (a wildcard counts as a single path), or the file itself at the root.
  # Under a key prefix, one wildcard covers the lot (the folder's own URL included).
  invalidation_paths = var.key_prefix != "" ? ["/${var.key_prefix}*"] : distinct([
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

  cache_control = lookup(local.cache_control, each.key, null)
}

resource "aws_s3_object" "generated_files" {
  for_each     = local.generated_files
  bucket       = var.bucket_name
  key          = each.key
  content      = each.value
  content_type = endswith(each.key, ".js") ? "text/javascript" : endswith(each.key, ".json") ? "application/json" : "text/plain"
  etag         = md5(each.value)
  # Config changes whenever an environment is rebuilt, so browsers must revalidate it
  cache_control = "no-cache"
}

resource "terraform_data" "invalidate_cache" {
  # Re-runs whenever any uploaded file changes. Needs the aws CLI wherever terraform runs.
  # Hashes what is uploaded (content and headers: CloudFront caches both), not the objects'
  # attributes: a new object's attributes are only known during apply, and a trigger that
  # changes between plan and apply fails the apply.
  triggers_replace = sha256(jsonencode(merge(
    { for key, file in local.files : key => [file.digests.md5, file.content_type, lookup(local.cache_control, key, "")] },
    { for key, content in local.generated_files : key => [md5(content), "no-cache"] },
  )))

  # Invalidate only after the new files are in the bucket
  depends_on = [aws_s3_object.files, aws_s3_object.generated_files]

  provisioner "local-exec" {
    command = "aws cloudfront create-invalidation --distribution-id ${var.cloudfront_distribution_id} --paths ${join(" ", [for path in local.invalidation_paths : "'${path}'"])}"
  }
}
