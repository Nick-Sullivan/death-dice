output "function_name" {
  description = "Name of the game lambda function"
  value       = aws_lambda_function.game.function_name
}

output "invoke_arn" {
  description = "Invoke ARN of the game lambda function, for API Gateway"
  value       = aws_lambda_function.game.invoke_arn
}

output "routes" {
  description = "Websocket route keys the game lambda serves"
  value       = local.routes
}

output "game_created_rule_name" {
  description = "Name of the rule that fires when a game is created"
  value       = aws_cloudwatch_event_rule.game_created.name
}

output "function_names" {
  description = "Names of all game lambda functions"
  value       = [aws_lambda_function.game.function_name]
}
