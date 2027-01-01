"""Asks for a player's account to be deleted, for someone who emailed instead of using the app
(docs/handling-deletion-requests.md). The daily job does the rest.

    mise run analytics:delete-account stage <email>         # finds the account
    mise run analytics:delete-account stage <email> --yes   # asks for it to be deleted
"""

import argparse
import json
import sys
from pathlib import Path

import boto3
from account_deletion import request_deletion

ROOT = Path(__file__).parents[3]
STATS_TABLES = {'production': 'DeathDiceStats', 'stage': 'DeathDiceStageStats'}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('env', choices=STATS_TABLES)
    parser.add_argument('email')
    parser.add_argument('--yes', action='store_true', help="ask for it to be deleted (it can't be undone)")
    args = parser.parse_args()

    permanent = json.loads((ROOT / f'terraform/environments/{args.env}/permanent_values.json').read_text())
    cognito = boto3.client('cognito-idp')
    try:
        user = cognito.admin_get_user(UserPoolId=permanent['cognito_user_pool_id'], Username=args.email)
    except cognito.exceptions.UserNotFoundException:
        sys.exit(f'No account on {args.env} has that email')
    account = next(a['Value'] for a in user['UserAttributes'] if a['Name'] == 'sub')
    print(f'Account {account}, made {user["UserCreateDate"]:%d %B %Y}')
    if not args.yes:
        print('Nothing has changed. Add --yes to delete it')
        return
    request_deletion(boto3.resource('dynamodb').Table(STATS_TABLES[args.env]), account)
    print('It will be deleted within a day')


if __name__ == '__main__':
    main()
