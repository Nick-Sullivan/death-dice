variable "prefix" {
  description = "Prefix of the components"
  type        = string
}

variable "server_folder" {
  description = "The Rust workspace (server/), with the Lambda built into target/lambda/history-replay/bootstrap"
  type        = string
}

variable "s3_arn" {
  description = "ARN of the S3 bucket with the game history"
  type        = string
}

variable "s3_name" {
  description = "Name of the S3 bucket with the game history"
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

variable "transform_finished_rule_arn" {
  description = "ARN of the rule that fires when transformation finishes"
  type        = string
}

variable "transform_finished_rule_name" {
  description = "Name of the rule that fires when transformation finishes"
  type        = string
}
