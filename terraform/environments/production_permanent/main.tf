terraform {
  required_version = "~> 1.15"
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "6.2.0"
    }
  }
  backend "s3" {
    bucket = "nicks-terraform-states"
    key    = "death_dice/production_permanent/terraform.tfstate"
    region = "ap-southeast-2"
  }
}

locals {
  terraform_output  = "production"
  prefix            = "DeathDice"
  prefix_lower      = "death-dice"
  auth_callback_url = "http://localhost:5500/website/"
  github_repository = "Nick-Sullivan/death-dice"
  flutter_env_param = "/DeathDice/Production/FlutterEnv" # written by the production stack
  tags = {
    Project = "Death Dice Permanent"
  }
}

provider "aws" {
  region = "ap-southeast-2"
  default_tags {
    tags = local.tags
  }
}

// S3 bucket to store game history forever

resource "aws_s3_bucket" "history" {
  bucket = "${local.prefix_lower}-database-history"
}

resource "aws_s3_bucket_acl" "history" {
  bucket = aws_s3_bucket.history.id
  acl    = "private"
}

// Deleting an account rewrites history files (docs/handling-deletion-requests.md). If that ever goes wrong, the
// old versions are here for 30 days.

resource "aws_s3_bucket_versioning" "history" {
  bucket = aws_s3_bucket.history.id
  versioning_configuration {
    status = "Enabled"
  }
}

resource "aws_s3_bucket_lifecycle_configuration" "history" {
  depends_on = [aws_s3_bucket_versioning.history]
  bucket     = aws_s3_bucket.history.id
  rule {
    id     = "DeleteOldVersions"
    status = "Enabled"
    filter {}
    noncurrent_version_expiration {
      noncurrent_days = 30
    }
  }
}

resource "aws_s3_bucket_metric" "history" {
  bucket = aws_s3_bucket.history.bucket
  name   = "EntireBucket"
}

// Cognito to store user signups

resource "aws_cognito_user_pool" "users" {
  name                     = local.prefix
  username_attributes      = ["email"]
  auto_verified_attributes = ["email"]
  account_recovery_setting {
    recovery_mechanism {
      name     = "verified_email"
      priority = 1
    }
  }
  password_policy {
    minimum_length                   = 6
    require_lowercase                = false
    require_numbers                  = false
    require_symbols                  = false
    require_uppercase                = false
    temporary_password_validity_days = 7
  }
  schema {
    name                     = "email"
    attribute_data_type      = "String"
    developer_only_attribute = false
    mutable                  = true
    required                 = true
    string_attribute_constraints {
      min_length = 5
      max_length = 2048
    }
  }
  user_attribute_update_settings {
    attributes_require_verification_before_update = ["email"]
  }
  verification_message_template {
    default_email_option = "CONFIRM_WITH_CODE"
  }
}

# Members can switch the Android app between production and stage (it reads cognito:groups from the
# ID token). Add people in the Cognito console, so no emails live in the repo.
resource "aws_cognito_user_group" "developers" {
  name         = "developers"
  user_pool_id = aws_cognito_user_pool.users.id
  description  = "Can switch the app to stage"
}

resource "aws_cognito_user_pool_domain" "users" {
  domain       = lower(local.prefix)
  user_pool_id = aws_cognito_user_pool.users.id
}

resource "aws_cognito_user_pool_client" "users" {
  name                                 = local.prefix
  user_pool_id                         = aws_cognito_user_pool.users.id
  callback_urls                        = [local.auth_callback_url]
  allowed_oauth_flows_user_pool_client = true
  allowed_oauth_flows                  = ["code", "implicit"]
  allowed_oauth_scopes                 = ["email", "openid"]
  supported_identity_providers         = ["COGNITO"]
  id_token_validity                    = 24 # hours
}

// GitHub Actions: lets the Flutter release workflow read the app's production config without
// stored AWS keys. The OIDC provider is one per AWS account, so it lives here (never destroyed).

data "aws_caller_identity" "current" {}
data "aws_region" "current" {}

resource "aws_iam_openid_connect_provider" "github" {
  url            = "https://token.actions.githubusercontent.com"
  client_id_list = ["sts.amazonaws.com"]
}

data "aws_iam_policy_document" "github_flutter_release_assume" {
  statement {
    actions = ["sts:AssumeRoleWithWebIdentity"]
    principals {
      type        = "Federated"
      identifiers = [aws_iam_openid_connect_provider.github.arn]
    }
    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:aud"
      values   = ["sts.amazonaws.com"]
    }
    condition {
      # Only workflows running on main (pushes and manual runs) can assume it
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:sub"
      values   = ["repo:${local.github_repository}:ref:refs/heads/main"]
    }
  }
}

data "aws_iam_policy_document" "github_flutter_release" {
  statement {
    actions   = ["ssm:GetParameter"]
    resources = ["arn:aws:ssm:${data.aws_region.current.region}:${data.aws_caller_identity.current.account_id}:parameter${local.flutter_env_param}"]
  }
}

resource "aws_iam_role" "github_flutter_release" {
  name               = "${local.prefix}GithubFlutterRelease"
  description        = "Assumed by the death-dice Flutter release workflow to read the app config"
  assume_role_policy = data.aws_iam_policy_document.github_flutter_release_assume.json
}

resource "aws_iam_role_policy" "github_flutter_release" {
  name   = "ReadFlutterEnv"
  role   = aws_iam_role.github_flutter_release.id
  policy = data.aws_iam_policy_document.github_flutter_release.json
}

// GitHub Actions: lets .github/workflows/deploy-production.yml run `tf:apply production` on every
// push to main. Trust is limited to this repo's main branch. Permissions cover the services the
// production stack manages, its terraform state, and the CloudFront invalidation of the website2
// upload. IAM is limited to roles and policies named DeathDice*.

data "aws_iam_policy_document" "github_deploy_assume" {
  statement {
    actions = ["sts:AssumeRoleWithWebIdentity"]
    principals {
      type        = "Federated"
      identifiers = [aws_iam_openid_connect_provider.github.arn]
    }
    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:aud"
      values   = ["sts.amazonaws.com"]
    }
    condition {
      test     = "StringEquals"
      variable = "token.actions.githubusercontent.com:sub"
      values   = ["repo:${local.github_repository}:ref:refs/heads/main"]
    }
  }
}

data "aws_iam_policy_document" "github_deploy" {
  statement {
    sid = "ManagedServices"
    actions = [
      "apigateway:*",
      "athena:*",
      "cloudwatch:*",
      "dynamodb:*",
      "events:*",
      "glue:*",
      "lambda:*",
      "logs:*",
      "s3:*",
      "sns:*",
      "sqs:*",
      "ssm:*",
    ]
    resources = ["*"]
  }
  statement {
    sid       = "InvalidateWebsite"
    actions   = ["cloudfront:CreateInvalidation", "cloudfront:GetInvalidation"]
    resources = ["*"]
  }
  statement {
    sid = "OwnRoles"
    actions = [
      "iam:*Role",
      "iam:*RolePolicy",
      "iam:*RolePolicies",
      "iam:ListAttachedRolePolicies",
      "iam:ListInstanceProfilesForRole",
      "iam:TagRole",
      "iam:UntagRole",
      "iam:PassRole",
    ]
    resources = ["arn:aws:iam::${data.aws_caller_identity.current.account_id}:role/DeathDice*"]
  }
  statement {
    sid       = "ReadPolicies"
    actions   = ["iam:GetPolicy", "iam:GetPolicyVersion", "iam:ListPolicies"]
    resources = ["*"]
  }
}

resource "aws_iam_role" "github_deploy" {
  name                 = "${local.prefix}GithubDeploy"
  description          = "Assumed by the death-dice production deploy workflow to run terraform apply"
  assume_role_policy   = data.aws_iam_policy_document.github_deploy_assume.json
  max_session_duration = 3600
}

resource "aws_iam_role_policy" "github_deploy" {
  name   = "DeployProduction"
  role   = aws_iam_role.github_deploy.id
  policy = data.aws_iam_policy_document.github_deploy.json
}
