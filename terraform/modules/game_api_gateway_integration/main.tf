# Edits an API gateway so API requests execute the appropriate lambda function

terraform {
  required_providers {
    aws = {
      source = "hashicorp/aws"
    }
  }
}

# Routes are different entry points for the websocket; every one goes to the same function

resource "aws_apigatewayv2_route" "all" {
  for_each  = toset(var.routes)
  api_id    = var.websocket_id
  route_key = each.value
  target    = "integrations/${aws_apigatewayv2_integration.game.id}"
}

# The integration connects the routes to the lambda

resource "aws_apigatewayv2_integration" "game" {
  api_id                    = var.websocket_id
  integration_type          = "AWS_PROXY"
  content_handling_strategy = "CONVERT_TO_TEXT"
  description               = "Lambda connection"
  integration_method        = "POST"
  integration_uri           = var.invoke_arn
}

# Permission to invoke the lambda, from any route of this API

resource "aws_lambda_permission" "game" {
  statement_id  = "AllowExecutionFromAPIGateway"
  action        = "lambda:InvokeFunction"
  function_name = var.function_name
  principal     = "apigateway.amazonaws.com"
  source_arn    = "${var.websocket_arn}/*/*"
}

# Deploy the websocket so it is accessible. Redeploys whenever the routes or the integration change.

resource "aws_apigatewayv2_deployment" "websocket" {
  depends_on  = [aws_apigatewayv2_route.all, aws_apigatewayv2_integration.game]
  api_id      = var.websocket_id
  description = "Terraform deployment"

  triggers = {
    redeployment = sha1(jsonencode([
      [for r in aws_apigatewayv2_route.all : [r.route_key, r.target]],
      aws_apigatewayv2_integration.game.integration_uri,
    ]))
  }

  lifecycle {
    create_before_destroy = true
  }
}

# Routes used to be keyed by their old Lambda's name. These keep them as the same routes, updated in
# place: otherwise terraform deletes and recreates each one, and a create that runs before its
# delete fails with "Route with key ... already exists".

moved {
  from = aws_apigatewayv2_route.all["Connect"]
  to   = aws_apigatewayv2_route.all["$connect"]
}

moved {
  from = aws_apigatewayv2_route.all["Disconnect"]
  to   = aws_apigatewayv2_route.all["$disconnect"]
}

moved {
  from = aws_apigatewayv2_route.all["Heartbeat"]
  to   = aws_apigatewayv2_route.all["heartbeat"]
}

moved {
  from = aws_apigatewayv2_route.all["GetSession"]
  to   = aws_apigatewayv2_route.all["getSession"]
}

moved {
  from = aws_apigatewayv2_route.all["SetSession"]
  to   = aws_apigatewayv2_route.all["setSession"]
}

moved {
  from = aws_apigatewayv2_route.all["DestroySession"]
  to   = aws_apigatewayv2_route.all["destroySession"]
}

moved {
  from = aws_apigatewayv2_route.all["SetNickname"]
  to   = aws_apigatewayv2_route.all["setNickname"]
}

moved {
  from = aws_apigatewayv2_route.all["CreateGame"]
  to   = aws_apigatewayv2_route.all["createGame"]
}

moved {
  from = aws_apigatewayv2_route.all["JoinGame"]
  to   = aws_apigatewayv2_route.all["joinGame"]
}

moved {
  from = aws_apigatewayv2_route.all["NewRound"]
  to   = aws_apigatewayv2_route.all["newRound"]
}

moved {
  from = aws_apigatewayv2_route.all["RollDice"]
  to   = aws_apigatewayv2_route.all["rollDice"]
}

moved {
  from = aws_apigatewayv2_route.all["StartSpectating"]
  to   = aws_apigatewayv2_route.all["startSpectating"]
}

moved {
  from = aws_apigatewayv2_route.all["StopSpectating"]
  to   = aws_apigatewayv2_route.all["stopSpectating"]
}
