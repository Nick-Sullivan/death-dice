variable "prefix" {
  description = "Prefix of the components"
  type        = string
}

variable "prefix_lower" {
  description = "Prefix of the components, in lowercase"
  type        = string
}

variable "aws_account_id" {
  description = "AWS account ID"
  type        = string
}

variable "s3_database_history_name" {
  description = "Name of the S3 bucket to store database history"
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
