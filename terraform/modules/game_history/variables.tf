variable "prefix" {
  description = "Prefix of the components"
  type        = string
}

variable "prefix_lower" {
  description = "Prefix of the components, in lowercase"
  type        = string
}

variable "lambda_folder" {
  description = "Location of the folder with lambda source code, expected to have a 'src' folder inside it"
  type        = string
}

variable "stream_arn" {
  description = "ARN of the DynamoDB stream"
  type        = string
}

variable "s3_name" {
  description = "Name of the S3 bucket to store database history"
  type        = string
}

variable "stats_table_arn" {
  description = "ARN of the DynamoDB table holding stats, and requests to delete accounts"
  type        = string
}

variable "stats_table_name" {
  description = "Name of the DynamoDB table holding stats, and requests to delete accounts"
  type        = string
}

variable "cognito_user_pool_id" {
  description = "The user pool that deleted accounts are removed from"
  type        = string
}

variable "aws_account_id" {
  description = "AWS account ID"
  type        = string
}
