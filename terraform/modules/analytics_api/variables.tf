
variable "prefix" {
  description = "Prefix of the components"
  type        = string
}

variable "cognito_user_pool_arn" {
  description = "The ARN of the Cognito user pool performing authorising"
  type        = string
}

variable "lambda_folder" {
  description = "Location of the folder with lambda source code, expected to have a 'src' folder inside it"
  type        = string
}

variable "aws_account_id" {
  description = "AWS account ID"
  type        = string
}

variable "stats_table_arn" {
  description = "ARN of the DynamoDB table holding stats"
  type        = string
}

variable "stats_table_name" {
  description = "Name of the DynamoDB table holding stats"
  type        = string
}
