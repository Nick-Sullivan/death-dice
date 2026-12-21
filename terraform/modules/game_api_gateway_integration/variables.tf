
variable "websocket_id" {
  description = "ID of the API Gateway created from the shell"
  type        = string
}

variable "websocket_arn" {
  description = "ARN of the API Gateway created from the shell"
  type        = string
}

variable "function_name" {
  description = "Name of the lambda function that serves every route"
  type        = string
}

variable "invoke_arn" {
  description = "Invoke ARN of that lambda function"
  type        = string
}

variable "routes" {
  description = "Websocket route keys, all sent to the one function"
  type        = list(string)
}
