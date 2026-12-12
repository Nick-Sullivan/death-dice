
output "gateway_url" {
  description = "URL for invoking API Gateway."
  value       = aws_api_gateway_stage.api.invoke_url
}

output "function_names" {
  description = "Names of the analytics API lambda functions"
  value       = [for f in aws_lambda_function.all : f.function_name]
}
