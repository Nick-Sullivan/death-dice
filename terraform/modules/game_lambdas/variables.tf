variable "prefix" {
  description = "Prefix of the Lambdas"
  type        = string
}

variable "lambda_folder" {
  description = "The Rust workspace (server/), with the Lambda built into target/lambda/game-lambda/bootstrap"
  type        = string
}

variable "table_arn" {
  description = "ARN of the database this lambda will be interacting with"
  type        = string
}

variable "websocket_table_arn" {
  description = "ARN of the websocket database this lambda will be interacting with"
  type        = string
}

variable "websocket_table_name" {
  description = "Name of the websocket database this lambda will be interacting with"
  type        = string
}


variable "gateway_url" {
  description = "URL for invoking API Gateway."
  type        = string
}

variable "aws_account_id" {
  description = "AWS account ID"
  type        = string
}

variable "websocket_execution_arn" {
  description = "Execution ARN of the websocket API, for posting to connections"
  type        = string
}

variable "rigged_dice_enabled" {
  description = "Let test nicknames (DUAL, POOL, ...) force dice values. Stage only, for browser tests"
  type        = bool
  default     = false
}

variable "cognito_user_pool_id" {
  description = "The user pool whose ID tokens prove a player's account"
  type        = string
}

variable "cognito_client_id" {
  description = "The app client those ID tokens must be issued for"
  type        = string
}

variable "cognito_jwks" {
  description = "The user pool's public signing keys (its jwks.json)"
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

variable "bug_reports_bucket_arn" {
  description = "ARN of the S3 bucket holding bug reports"
  type        = string
}

variable "bug_reports_bucket_name" {
  description = "Name of the S3 bucket holding bug reports"
  type        = string
}
