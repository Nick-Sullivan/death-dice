# Creates the S3 bucket, adds all files from src, and makes it public.

terraform {
  required_providers {
    aws = {
      source = "hashicorp/aws"
    }
  }
}

resource "aws_s3_bucket" "bucket" {
  bucket = var.name
}

resource "aws_s3_bucket_website_configuration" "bucket" {
  bucket = aws_s3_bucket.bucket.bucket
  index_document {
    suffix = "index.html"
  }
}

resource "aws_s3_bucket_public_access_block" "bucket" {
  bucket = aws_s3_bucket.bucket.id
}

resource "aws_s3_bucket_policy" "bucket_policy" {
  depends_on = [aws_s3_bucket_public_access_block.bucket]
  bucket     = aws_s3_bucket.bucket.id
  policy     = data.aws_iam_policy_document.allow_public_get.json
}

data "aws_iam_policy_document" "allow_public_get" {
  statement {
    actions = [
      "s3:GetObject"
    ]
    principals {
      type        = "AWS"
      identifiers = ["*"]
    }
    resources = [
      "arn:aws:s3:::${aws_s3_bucket.bucket.id}/*"
    ]
    sid = "PublicReadGetObject"
  }
}

module "template_files" {
  # Calculates the content_type of each file.
  # https://registry.terraform.io/modules/hashicorp/dir/template/latest
  source   = "hashicorp/dir/template"
  base_dir = var.source_folder
}

resource "aws_s3_object" "static_files" {
  # Loads all files to the s3 bucket, except ones terraform generates (uploaded below)
  for_each     = { for k, v in module.template_files.files : k => v if !contains(keys(var.generated_files), k) }
  bucket       = aws_s3_bucket.bucket.id
  key          = each.key
  content_type = each.value.content_type
  source       = each.value.source_path
  content      = each.value.content
  etag         = each.value.digests.md5
}

resource "aws_s3_object" "generated_files" {
  # Uploaded from terraform values, so it doesn't depend on a local file existing at plan time
  for_each     = var.generated_files
  bucket       = aws_s3_bucket.bucket.id
  key          = each.key
  content      = each.value
  content_type = "text/javascript"
  etag         = md5(each.value)
  # Config changes whenever an environment is rebuilt, so browsers must revalidate it
  cache_control = "no-cache"
}
