variable "prefix" {
  description = "Prefix of the components"
  type        = string
}

variable "admin_email" {
  description = "Email to send errors to"
  type        = string
}

variable "game_created_rule_name" {
  description = "Name of the GameCreated event rule"
  type        = string
}

variable "lambda_function_names" {
  description = "Lambda functions to alarm on when they error"
  type        = list(string)
}
