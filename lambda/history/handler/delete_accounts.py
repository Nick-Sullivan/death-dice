import os

import boto3
from account_deletion import delete_requested

session = boto3.Session()


def delete_accounts(event, context):
    """Once a day, deletes the accounts that have asked for it"""
    done = delete_requested(
        s3=session.client('s3'),
        bucket=os.environ['BUCKET_NAME'],
        table=session.resource('dynamodb').Table(os.environ['STATS_TABLE_NAME']),
        cognito=session.client('cognito-idp'),
        pool=os.environ['COGNITO_USER_POOL_ID'],
    )
    print(f'{done["accounts"]} accounts to delete, {done["files"]} history files changed')
    return done
