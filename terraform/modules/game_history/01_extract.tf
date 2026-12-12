terraform {
  required_providers {
    aws = {
      source = "hashicorp/aws"
    }
  }
}

locals {
  extract_name      = "${var.prefix}-Extract"
  extract_fail_name = "${var.prefix}-ExtractDeadLetterQueue"
}


# DynamoDB stream triggers an extraction lambda

resource "aws_lambda_event_source_mapping" "extract" {
  event_source_arn                   = var.stream_arn
  function_name                      = aws_lambda_function.extract.function_name
  starting_position                  = "LATEST"
  batch_size                         = 1000
  maximum_batching_window_in_seconds = 300 # max 300
}


# Extract lambda uploads the data to SQS, to batch the data

data "archive_file" "layer" {
  type        = "zip"
  source_dir  = "${var.lambda_folder}/layer"
  excludes    = ["**/__pycache__/**"]
  output_path = "${var.lambda_folder}/zip/layer.zip"
}

data "archive_file" "extract" {
  type        = "zip"
  source_file = "${var.lambda_folder}/handler/extract.py"
  output_path = "${var.lambda_folder}/zip/extract.zip"
}

resource "aws_lambda_layer_version" "layer" {
  filename            = "${var.lambda_folder}/zip/layer.zip"
  layer_name          = "${local.extract_name}Layer"
  compatible_runtimes = ["python3.12"]
  source_code_hash    = data.archive_file.layer.output_base64sha256
}

resource "aws_lambda_function" "extract" {
  filename                       = "${var.lambda_folder}/zip/extract.zip"
  function_name                  = local.extract_name
  handler                        = "extract.extract"
  role                           = aws_iam_role.extract.arn
  runtime                        = "python3.12"
  memory_size                    = 128 # MB
  timeout                        = 10
  reserved_concurrent_executions = 1
  layers                         = [aws_lambda_layer_version.layer.arn, ]
  source_code_hash               = data.archive_file.extract.output_base64sha256
  depends_on                     = [aws_cloudwatch_log_group.extract, aws_iam_role_policy.extract]
  environment {
    variables = {
      "QUEUE_URL" : aws_sqs_queue.extract.url,
    }
  }
}


# Lambda permissions

data "aws_iam_policy_document" "read_dynamodb" {
  statement {
    actions = [
      "dynamodb:GetRecords",
      "dynamodb:GetShardIterator",
      "dynamodb:DescribeStream",
      "dynamodb:ListStreams",
    ]
    effect = "Allow"
    resources = [
      var.stream_arn,
    ]
  }
}

data "aws_iam_policy_document" "upload_to_sqs" {
  statement {
    actions = [
      "sqs:SendMessage",
    ]
    effect = "Allow"
    resources = [
      aws_sqs_queue.extract.arn,
    ]
  }
}

data "aws_iam_policy_document" "extract_logging" {
  # Write to the terraform-managed log group only. Deliberately no logs:CreateLogGroup,
  # so a late invocation can't recreate a log group after terraform destroys it.
  statement {
    actions   = ["logs:CreateLogStream", "logs:PutLogEvents"]
    effect    = "Allow"
    resources = ["${aws_cloudwatch_log_group.extract.arn}:*"]
  }
}

resource "aws_iam_role" "extract" {
  name               = "${var.prefix}-LamdbaExtractRole"
  description        = "Allows Lambda to read from DynamoDB and upload to SQS"
  assume_role_policy = data.aws_iam_policy_document.lambda_assume_role.json
}

resource "aws_iam_role_policy" "extract" {
  for_each = {
    Logging    = data.aws_iam_policy_document.extract_logging.json
    ReadStream = data.aws_iam_policy_document.read_dynamodb.json
    SqsUpload  = data.aws_iam_policy_document.upload_to_sqs.json
  }
  name   = each.key
  role   = aws_iam_role.extract.id
  policy = each.value
}


# Cloudwatch logs

resource "aws_cloudwatch_log_group" "extract" {
  name              = "/aws/lambda/${local.extract_name}"
  retention_in_days = 90
}


# SQS queue holds all the data until we want to transform. If transformation fails, messages will go to the dead letter queue.

resource "aws_sqs_queue" "extract" {
  name                       = local.extract_name
  visibility_timeout_seconds = 180 # 6x the Transform timeout, so messages don't reappear mid-run
  message_retention_seconds  = 14 * 24 * 60 * 60
  redrive_policy = jsonencode({
    deadLetterTargetArn = aws_sqs_queue.extract_dead_letter.arn
    maxReceiveCount     = 3
  })
}

resource "aws_sqs_queue" "extract_dead_letter" {
  name                      = local.extract_fail_name
  message_retention_seconds = 14 * 24 * 60 * 60
}

resource "aws_sqs_queue_redrive_allow_policy" "extract" {
  queue_url = aws_sqs_queue.extract_dead_letter.id

  redrive_allow_policy = jsonencode({
    redrivePermission = "byQueue",
    sourceQueueArns   = [aws_sqs_queue.extract.arn]
  })
}