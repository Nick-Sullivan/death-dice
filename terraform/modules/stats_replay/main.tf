# Counts the game history in S3 into each account's total in the stats table: each new day after the daily
# Transform, or all of it when invoked with {"mode": "full"} (`mise run analytics:backfill`).

terraform {
  required_providers {
    aws = {
      source = "hashicorp/aws"
    }
  }
}

locals {
  lambda_name = "${var.prefix}-Replay"
}

resource "aws_cloudwatch_event_target" "replay" {
  rule      = var.transform_finished_rule_name
  target_id = "InvokeReplayLambda"
  arn       = aws_lambda_function.replay.arn
}

resource "aws_lambda_permission" "replay" {
  statement_id  = "AllowExecutionFromEventBus"
  action        = "lambda:InvokeFunction"
  function_name = aws_lambda_function.replay.function_name
  principal     = "events.amazonaws.com"
  source_arn    = var.transform_finished_rule_arn
}

# The Rust binary in server/crates/history-replay, built by `mise run server:build`

data "archive_file" "bootstrap" {
  type        = "zip"
  source_file = "${var.server_folder}/target/lambda/history-replay/bootstrap"
  output_path = "${var.server_folder}/target/lambda/history-replay.zip"
}

resource "aws_lambda_function" "replay" {
  filename                       = data.archive_file.bootstrap.output_path
  function_name                  = local.lambda_name
  handler                        = "bootstrap"
  role                           = aws_iam_role.replay.arn
  runtime                        = "provided.al2023"
  architectures                  = ["arm64"]
  memory_size                    = 1024
  timeout                        = 900
  reserved_concurrent_executions = 1 # a full replay and the nightly job must not overlap
  source_code_hash               = data.archive_file.bootstrap.output_base64sha256
  depends_on                     = [aws_cloudwatch_log_group.replay, aws_iam_role_policy.replay]
  logging_config {
    log_format = "JSON"
  }
  environment {
    variables = {
      "BUCKET_NAME" : var.s3_name,
      "STATS_TABLE_NAME" : var.stats_table_name,
    }
  }
}

# Permissions

data "aws_iam_policy_document" "assume_role" {
  statement {
    actions = ["sts:AssumeRole"]
    effect  = "Allow"
    principals {
      type        = "Service"
      identifiers = ["lambda.amazonaws.com"]
    }
  }
}

data "aws_iam_policy_document" "read_history" {
  statement {
    actions   = ["s3:ListBucket"]
    effect    = "Allow"
    resources = [var.s3_arn]
  }
  statement {
    actions   = ["s3:GetObject"]
    effect    = "Allow"
    resources = ["${var.s3_arn}/data/*"]
  }
}

data "aws_iam_policy_document" "write_totals" {
  statement {
    actions   = ["dynamodb:GetItem", "dynamodb:PutItem", "dynamodb:Scan"]
    effect    = "Allow"
    resources = [var.stats_table_arn]
  }
}

data "aws_iam_policy_document" "logging" {
  # Write to the terraform-managed log group only. Deliberately no logs:CreateLogGroup,
  # so a late invocation can't recreate a log group after terraform destroys it.
  statement {
    actions   = ["logs:CreateLogStream", "logs:PutLogEvents"]
    effect    = "Allow"
    resources = ["${aws_cloudwatch_log_group.replay.arn}:*"]
  }
}

resource "aws_iam_role" "replay" {
  name               = "${local.lambda_name}Role"
  description        = "Allows Lambda to count the game history into stats"
  assume_role_policy = data.aws_iam_policy_document.assume_role.json
}

resource "aws_iam_role_policy" "replay" {
  for_each = {
    Logging     = data.aws_iam_policy_document.logging.json
    ReadHistory = data.aws_iam_policy_document.read_history.json
    WriteTotals = data.aws_iam_policy_document.write_totals.json
  }
  name   = each.key
  role   = aws_iam_role.replay.id
  policy = each.value
}

# Logs

resource "aws_cloudwatch_log_group" "replay" {
  name              = "/aws/lambda/${local.lambda_name}"
  retention_in_days = 90
}
