# Once a day, a Lambda deletes the accounts that have asked for it: their login, their stats, and their name and
# account ID in the history files (docs/handling-deletion-requests.md).

locals {
  delete_name = "${var.prefix}-DeleteAccounts"
}

resource "aws_cloudwatch_event_rule" "delete_accounts" {
  name                = local.delete_name
  description         = "Delete accounts daily"
  schedule_expression = "cron(30 2 * * ? *)" # 1:00pm adelaide time, after Transform and the stats replay
}

resource "aws_cloudwatch_event_target" "delete_accounts" {
  rule      = aws_cloudwatch_event_rule.delete_accounts.name
  target_id = "InvokeDeleteAccountsLambda"
  arn       = aws_lambda_function.delete_accounts.arn
}

resource "aws_lambda_permission" "delete_accounts" {
  statement_id  = "AllowExecutionFromEventBus"
  action        = "lambda:InvokeFunction"
  function_name = aws_lambda_function.delete_accounts.arn
  principal     = "events.amazonaws.com"
  source_arn    = aws_cloudwatch_event_rule.delete_accounts.arn
}

data "archive_file" "delete_accounts" {
  type        = "zip"
  source_file = "${var.lambda_folder}/handler/delete_accounts.py"
  output_path = "${var.lambda_folder}/zip/delete_accounts.zip"
}

resource "aws_lambda_function" "delete_accounts" {
  filename                       = "${var.lambda_folder}/zip/delete_accounts.zip"
  function_name                  = local.delete_name
  handler                        = "delete_accounts.delete_accounts"
  role                           = aws_iam_role.delete_accounts.arn
  runtime                        = "python3.12"
  memory_size                    = 1024 # MB
  timeout                        = 900  # it reads all of history, if anyone has asked
  reserved_concurrent_executions = 1
  source_code_hash               = data.archive_file.delete_accounts.output_base64sha256
  layers                         = aws_lambda_function.transform.layers
  depends_on                     = [aws_cloudwatch_log_group.delete_accounts, aws_iam_role_policy.delete_accounts]
  environment {
    variables = {
      "BUCKET_NAME" : var.s3_name,
      "STATS_TABLE_NAME" : var.stats_table_name,
      "COGNITO_USER_POOL_ID" : var.cognito_user_pool_id,
    }
  }
}


# Lambda permissions

data "aws_iam_policy_document" "rewrite_history" {
  statement {
    actions   = ["s3:ListBucket"]
    effect    = "Allow"
    resources = [local.s3_arn]
  }
  statement {
    actions   = ["s3:GetObject", "s3:PutObject"]
    effect    = "Allow"
    resources = ["${local.s3_arn}/data/*"]
  }
}

data "aws_iam_policy_document" "delete_stats" {
  statement {
    actions   = ["dynamodb:Query", "dynamodb:DeleteItem"]
    effect    = "Allow"
    resources = [var.stats_table_arn]
  }
}

data "aws_iam_policy_document" "delete_logins" {
  statement {
    actions   = ["cognito-idp:ListUsers", "cognito-idp:AdminDeleteUser"]
    effect    = "Allow"
    resources = ["arn:aws:cognito-idp:${data.aws_region.current.region}:${var.aws_account_id}:userpool/${var.cognito_user_pool_id}"]
  }
}

data "aws_iam_policy_document" "delete_accounts_logging" {
  # As for Transform: no logs:CreateLogGroup
  statement {
    actions   = ["logs:CreateLogStream", "logs:PutLogEvents"]
    effect    = "Allow"
    resources = ["${aws_cloudwatch_log_group.delete_accounts.arn}:*"]
  }
}

resource "aws_iam_role" "delete_accounts" {
  name               = "${var.prefix}-LambdaDeleteAccountsRole"
  description        = "Allows Lambda to delete accounts that have asked for it"
  assume_role_policy = data.aws_iam_policy_document.lambda_assume_role.json
}

resource "aws_iam_role_policy" "delete_accounts" {
  for_each = {
    Logging        = data.aws_iam_policy_document.delete_accounts_logging.json
    RewriteHistory = data.aws_iam_policy_document.rewrite_history.json
    DeleteStats    = data.aws_iam_policy_document.delete_stats.json
    DeleteLogins   = data.aws_iam_policy_document.delete_logins.json
  }
  name   = each.key
  role   = aws_iam_role.delete_accounts.id
  policy = each.value
}

resource "aws_cloudwatch_log_group" "delete_accounts" {
  name              = "/aws/lambda/${local.delete_name}"
  retention_in_days = 90
}
