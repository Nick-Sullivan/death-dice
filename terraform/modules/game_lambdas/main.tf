# Creates the Lambda functions, serverless execution that can be invoked by other components

terraform {
  required_providers {
    aws = {
      source = "hashicorp/aws"
    }
  }
}

locals {
  lambdas = {
    "Connect" = {
      name  = "${var.prefix}-Connect"
      route = "$connect"
    },
    "GetSession" = {
      name  = "${var.prefix}-GetSession"
      route = "getSession"
    },
    "SetSession" = {
      name  = "${var.prefix}-SetSession"
      route = "setSession"
    },
    "DestroySession" = {
      name  = "${var.prefix}-DestroySession"
      route = "destroySession"
    },
    "Disconnect" = {
      name  = "${var.prefix}-Disconnect"
      route = "$disconnect"
    },
    "CreateGame" = {
      name  = "${var.prefix}-CreateGame"
      route = "createGame"
    },
    "Heartbeat" = {
      name  = "${var.prefix}-Heartbeat"
      route = "heartbeat"
    },
    "JoinGame" = {
      name  = "${var.prefix}-JoinGame"
      route = "joinGame"
    },
    "NewRound" = {
      name  = "${var.prefix}-NewRound"
      route = "newRound"
    },
    "RollDice" = {
      name  = "${var.prefix}-RollDice"
      route = "rollDice"
    },
    "SetNickname" = {
      name  = "${var.prefix}-SetNickname"
      route = "setNickname"
    },
    "StartSpectating" = {
      name  = "${var.prefix}-StartSpectating"
      route = "startSpectating"
    },
    "StopSpectating" = {
      name  = "${var.prefix}-StopSpectating"
      route = "stopSpectating"
    },
    "CheckSessionTimeout" = {
      name  = "${var.prefix}-CheckSessionTimeout"
      route = "checkSessionTimeout"
    },
  }
}

# Logging for all lambda invocations, print statements will appear here

resource "aws_cloudwatch_log_group" "all" {
  for_each          = local.lambdas
  name              = "/aws/lambda/${each.value.name}"
  retention_in_days = 90
}

# Every function runs the same Rust binary (server/crates/game-aws), which routes on the event it gets.
# Build it first with `mise run server:build` (tf:plan and tf:apply do this).

data "archive_file" "bootstrap" {
  type        = "zip"
  source_file = "${var.lambda_folder}/target/lambda/game-lambda/bootstrap"
  output_path = "${var.lambda_folder}/target/lambda/game-lambda.zip"
}

resource "aws_lambda_function" "all" {
  for_each         = local.lambdas
  filename         = data.archive_file.bootstrap.output_path
  function_name    = each.value.name
  handler          = "bootstrap"
  role             = aws_iam_role.role.arn
  runtime          = "provided.al2023"
  architectures    = ["arm64"]
  timeout          = 10
  source_code_hash = data.archive_file.bootstrap.output_base64sha256
  depends_on       = [aws_cloudwatch_log_group.all, aws_iam_role_policy.role]
  environment {
    variables = {
      "PROJECT" : var.prefix,
      "GATEWAY_URL" : var.gateway_url,
      "WEBSOCKET_TABLE_NAME" : var.websocket_table_name,
      "DISCONNECT_TIMEOUT" : aws_sqs_queue.websocket_disconnected_queue.delay_seconds,
      "RIGGED_DICE_ENABLED" : tostring(var.rigged_dice_enabled),
    }
  }
}

# Permissions

data "aws_iam_policy_document" "assume_role" {
  # Allow Lambda to assume a role so it can execute
  statement {
    actions = ["sts:AssumeRole"]
    effect  = "Allow"
    principals {
      type        = "Service"
      identifiers = ["lambda.amazonaws.com"]
    }
  }
}

data "aws_iam_policy_document" "access_dynamodb" {
  # Allow Lambda to interact with the dynamo database
  statement {
    actions = [
      "dynamodb:ConditionCheckItem",
      "dynamodb:DeleteItem",
      "dynamodb:GetItem",
      "dynamodb:PutItem",
      "dynamodb:Query",
      "dynamodb:Scan",
      "dynamodb:UpdateItem",
    ]
    effect    = "Allow"
    resources = [var.table_arn, var.websocket_table_arn]
  }
}

data "aws_iam_policy_document" "api_connections" {
  # Allow Lambda to send messages to API gateway connections
  statement {
    actions = [
      "execute-api:ManageConnections",
    ]
    effect    = "Allow"
    resources = ["${var.websocket_execution_arn}/*"]
  }
}

data "aws_iam_policy_document" "put_event" {
  statement {
    actions = [
      "events:PutEvents",
    ]
    effect = "Allow"
    resources = [
      "arn:aws:events:${data.aws_region.current.region}:${var.aws_account_id}:event-bus/default",
    ]
  }
}

data "aws_iam_policy_document" "read_sqs" {
  statement {
    actions = [
      "sqs:ReceiveMessage",
      "sqs:DeleteMessage",
      "sqs:GetQueueAttributes",
    ]
    effect = "Allow"
    resources = [
      aws_sqs_queue.websocket_disconnected_queue.arn,
    ]
  }
}

data "aws_iam_policy_document" "logging" {
  # Write to the terraform-managed log group only. Deliberately no logs:CreateLogGroup,
  # so a late invocation can't recreate a log group after terraform destroys it.
  statement {
    actions   = ["logs:CreateLogStream", "logs:PutLogEvents"]
    effect    = "Allow"
    resources = [for g in aws_cloudwatch_log_group.all : "${g.arn}:*"]
  }
}

resource "aws_iam_role" "role" {
  # Permissions for the Lambda
  name               = "${var.prefix}LamdbaRole"
  description        = "Allows Lambda to write to Cloudwatch"
  assume_role_policy = data.aws_iam_policy_document.assume_role.json
}

resource "aws_iam_role_policy" "role" {
  for_each = {
    Logging               = data.aws_iam_policy_document.logging.json
    DynamoWriteAccess     = data.aws_iam_policy_document.access_dynamodb.json
    ApiGatewayConnections = data.aws_iam_policy_document.api_connections.json
    PutEvent              = data.aws_iam_policy_document.put_event.json
    ReadSqs               = data.aws_iam_policy_document.read_sqs.json
  }
  name   = each.key
  role   = aws_iam_role.role.id
  policy = each.value
}

# Events

resource "aws_cloudwatch_event_rule" "game_created" {
  name          = "${var.prefix}-GameCreated"
  description   = "A game has been created"
  event_pattern = <<-EOF
    {
      "source": ["${var.prefix}.GameCreated"],
      "detail-type": ["Game created"]
    }
  EOF
}

resource "aws_cloudwatch_event_target" "game_created" {
  rule      = aws_cloudwatch_event_rule.game_created.name
  target_id = "SendToCloudWatch"
  arn       = aws_cloudwatch_log_group.game_created.arn
  retry_policy {
    maximum_retry_attempts       = 0
    maximum_event_age_in_seconds = 24 * 60 * 60
  }
}

resource "aws_cloudwatch_log_group" "game_created" {
  name              = "/aws/events/${aws_cloudwatch_event_rule.game_created.name}"
  retention_in_days = 90
}

resource "aws_cloudwatch_event_rule" "websocket_disconnected" {
  name          = "${var.prefix}-WebsocketDisconnected"
  description   = "A player has disconnected from the websocket"
  event_pattern = <<-EOF
    {
      "source": ["${var.prefix}.Websocket"],
      "detail-type": ["Disconnected"]
    }
  EOF
}

resource "aws_cloudwatch_event_target" "websocket_disconnected" {
  rule      = aws_cloudwatch_event_rule.websocket_disconnected.name
  target_id = "SendToCloudWatch"
  arn       = aws_cloudwatch_log_group.websocket_disconnected.arn
  retry_policy {
    maximum_retry_attempts       = 0
    maximum_event_age_in_seconds = 24 * 60 * 60
  }
}

resource "aws_cloudwatch_log_group" "websocket_disconnected" {
  name              = "/aws/events/${aws_cloudwatch_event_rule.websocket_disconnected.name}"
  retention_in_days = 90
}

# SQS queue to delay event invocation

resource "aws_cloudwatch_event_target" "websocket_disconnected_queue" {
  rule      = aws_cloudwatch_event_rule.websocket_disconnected.name
  target_id = "AddToSqs"
  arn       = aws_sqs_queue.websocket_disconnected_queue.arn
  retry_policy {
    maximum_retry_attempts       = 0
    maximum_event_age_in_seconds = 60
  }
}

resource "aws_sqs_queue" "websocket_disconnected_queue" {
  name                      = "${var.prefix}-WebsocketDisconnection"
  delay_seconds             = 60
  message_retention_seconds = 6 * 60 * 60
}

resource "aws_sqs_queue_policy" "websocket_disconnected_queue" {
  queue_url = aws_sqs_queue.websocket_disconnected_queue.id
  policy    = data.aws_iam_policy_document.websocket_disconnected_queue.json
}

data "aws_iam_policy_document" "websocket_disconnected_queue" {
  statement {
    actions = [
      "sqs:SendMessage",
    ]
    effect = "Allow"
    resources = [
      aws_sqs_queue.websocket_disconnected_queue.arn,
    ]
    principals {
      type        = "Service"
      identifiers = ["events.amazonaws.com"]
    }
    condition {
      test     = "ArnEquals"
      variable = "aws:SourceArn"
      values   = [aws_cloudwatch_event_rule.websocket_disconnected.arn]
    }
  }
}

resource "aws_lambda_event_source_mapping" "check_session_timeout" {
  event_source_arn = aws_sqs_queue.websocket_disconnected_queue.arn
  function_name    = aws_lambda_function.all["CheckSessionTimeout"].function_name # resource ref so the function is created first
  batch_size       = 1
}

data "aws_region" "current" {}
