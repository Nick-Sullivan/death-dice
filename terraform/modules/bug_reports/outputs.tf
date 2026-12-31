output "bucket_arn" {
  description = "ARN of the S3 bucket holding bug reports"
  value       = aws_s3_bucket.reports.arn
}

output "bucket_name" {
  description = "Name of the S3 bucket holding bug reports"
  value       = aws_s3_bucket.reports.bucket
}
