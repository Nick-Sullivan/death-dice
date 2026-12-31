output "function_names" {
  description = "Names of the replay lambda functions"
  value       = [aws_lambda_function.replay.function_name]
}
