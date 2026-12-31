# A private bucket for players' bug reports. The page uploads each one with a URL the game Lambda signs
# (server/crates/game-aws/src/bugs.rs). They can show players' names, so they're deleted after 90 days.

terraform {
  required_providers {
    aws = {
      source = "hashicorp/aws"
    }
  }
}

resource "aws_s3_bucket" "reports" {
  bucket        = var.name
  force_destroy = true # so tf:destroy works with reports still in it
}

resource "aws_s3_bucket_public_access_block" "reports" {
  bucket                  = aws_s3_bucket.reports.id
  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

resource "aws_s3_bucket_cors_configuration" "reports" {
  bucket = aws_s3_bucket.reports.id
  cors_rule {
    allowed_methods = ["PUT"]
    allowed_origins = ["https://100percentofthetimehotspaghetti.com"]
    allowed_headers = ["content-type"]
  }
}

resource "aws_s3_bucket_lifecycle_configuration" "reports" {
  bucket = aws_s3_bucket.reports.id
  rule {
    id     = "DeleteOldReports"
    status = "Enabled"
    filter {}
    expiration {
      days = 90
    }
  }
}
