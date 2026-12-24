output "client_id" {
  description = "ID of the Cognito client"
  value       = local.permanent_output.cognito_client_id
}

output "gateway_url" {
  description = "URL for invoking API Gateway."
  value       = module.game.gateway_url
}

output "analytics_gateway_url" {
  description = "URL for invoking analytics API Gateway."
  value       = module.analytics.gateway_url
}

output "public_url" {
  description = "URL of the static website"
  value       = module.s3_bucket.public_url
}


# Save output for using website/app

resource "local_file" "website" {
  content  = local.website_config
  filename = "../../../website/js/terraform.js"
}

