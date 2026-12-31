output "s3_database_history_arn" {
  description = "ARN of the s3 bucket saving history"
  value       = module.game_history.s3_arn
}

output "transform_finished_rule_arn" {
  description = "ARN of the rule that fires when transformation has finished"
  value       = module.game_history.transform_finished_rule_arn
}

output "transform_finished_rule_name" {
  description = "Name of the rule that fires when transformation has finished"
  value       = module.game_history.transform_finished_rule_name
}

output "game_created_rule_name" {
  description = "Name of the rule that fires when a game is created"
  value       = module.game_lambdas.game_created_rule_name
}

output "gateway_url" {
  description = "URL for invoking API Gateway."
  value       = module.game_api_gateway_shell.gateway_url
}

output "function_names" {
  description = "Names of all lambda functions in the game module"
  value       = concat(module.game_lambdas.function_names, module.game_history.function_names)
}

output "stats_table_arn" {
  description = "ARN of the DynamoDB table holding stats"
  value       = module.game_database.stats_table_arn
}

output "stats_table_name" {
  description = "Name of the DynamoDB table holding stats"
  value       = module.game_database.stats_table_name
}
