
output "gateway_url" {
  description = "URL for invoking analytics API Gateway."
  value       = module.analytics_api.gateway_url
}

output "function_names" {
  description = "Names of all lambda functions in the analytics module"
  value       = concat(module.analytics_process.function_names, module.analytics_cache.function_names, module.analytics_api.function_names, module.stats_replay.function_names)
}
