import json
import os

import boto3


def account_from(event):
    """The caller's account: the `sub` of the ID token that API Gateway's Cognito authorizer checked.
    Any account_id in the body is ignored, so nobody can read someone else's stats."""
    claims = ((event.get('requestContext') or {}).get('authorizer') or {}).get('claims') or {}
    return claims.get('sub')


def get_statistics(event, context):
    account_id = account_from(event)
    if not account_id:
        # Only reachable if the authorizer is missing: API Gateway rejects unauthenticated calls first
        return {'statusCode': 401, 'body': json.dumps({'error': 'not logged in'})}

    # The account's total from history, which is up to three days behind. Only apps from before website2 ask
    # for it: website2 gets live stats from the game server (getProgress).
    dynamodb = boto3.Session().client('dynamodb')
    result = dynamodb.get_item(
        TableName=os.environ['STATS_TABLE_NAME'],
        Key={'account_id': {'S': account_id}, 'sk': {'S': 'total'}},
    )
    total = json.loads(result['Item']['value']['S']) if 'Item' in result else {'progress': {'counts': {}}}

    return {
        'statusCode': 200,
        'body': json.dumps(total['progress']['counts']),
    }
