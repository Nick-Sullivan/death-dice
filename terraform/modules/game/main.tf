
# Users interact with an API URL

module "game_api_gateway_shell" {
  source = "./../../modules/game_api_gateway_shell"
  name   = var.prefix
}


# The API triggers a lambda

module "game_api_gateway_integration" {
  source        = "./../../modules/game_api_gateway_integration"
  function_name = module.game_lambdas.function_name
  invoke_arn    = module.game_lambdas.invoke_arn
  routes        = module.game_lambdas.routes
  websocket_id  = module.game_api_gateway_shell.websocket_id
  websocket_arn = module.game_api_gateway_shell.websocket_arn
}


# The lambda's update game state

# The user pool's public keys, read once at deploy time so the game never fetches them at runtime.
# Cognito doesn't rotate them.
data "http" "cognito_jwks" {
  url = "https://cognito-idp.${split("_", var.cognito_user_pool_id)[0]}.amazonaws.com/${var.cognito_user_pool_id}/.well-known/jwks.json"

  lifecycle {
    postcondition {
      condition     = self.status_code == 200 && length(jsondecode(self.response_body).keys) > 0
      error_message = "Couldn't read the user pool's signing keys."
    }
  }
}

module "game_lambdas" {
  source                  = "./../../modules/game_lambdas"
  lambda_folder           = "${path.root}/../../../server"
  aws_account_id          = var.aws_account_id
  prefix                  = var.prefix
  gateway_url             = module.game_api_gateway_shell.gateway_url
  websocket_execution_arn = module.game_api_gateway_shell.websocket_arn
  rigged_dice_enabled     = var.rigged_dice_enabled
  cognito_user_pool_id    = var.cognito_user_pool_id
  cognito_client_id       = var.cognito_client_id
  cognito_jwks            = data.http.cognito_jwks.response_body
  table_arn               = module.game_database.table_arn
  websocket_table_arn     = module.game_database.websocket_table_arn
  websocket_table_name    = module.game_database.websocket_table_name
  stats_table_arn         = module.game_database.stats_table_arn
  stats_table_name        = module.game_database.stats_table_name
  bug_reports_bucket_arn  = module.bug_reports.bucket_arn
  bug_reports_bucket_name = module.bug_reports.bucket_name
}


# Players' bug reports, uploaded by the page

module "bug_reports" {
  source = "./../../modules/bug_reports"
  name   = "${var.prefix_lower}-bug-reports"
}


# The database stores the game state

module "game_database" {
  source = "./../../modules/game_database"
  prefix = var.prefix
}


# Whenever the game state changes, we save it to S3

module "game_history" {
  source               = "./../../modules/game_history"
  lambda_folder        = "${path.root}/../../../lambda/history"
  aws_account_id       = var.aws_account_id
  prefix               = var.prefix
  prefix_lower         = var.prefix_lower
  s3_name              = var.s3_database_history_name
  stream_arn           = module.game_database.stream_arn
  stats_table_arn      = module.game_database.stats_table_arn
  stats_table_name     = module.game_database.stats_table_name
  cognito_user_pool_id = var.cognito_user_pool_id
}
