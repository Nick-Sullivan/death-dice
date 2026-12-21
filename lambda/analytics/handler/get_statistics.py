import json
import os
from collections import defaultdict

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

    dynamodb = boto3.Session().client('dynamodb')
    result = dynamodb.query(
        TableName=os.environ['RESULT_CACHE_TABLE_NAME'],
        KeyConditionExpression='account_id = :account_id',
        ExpressionAttributeValues={':account_id': {'S': account_id}},
    )

    stats_by_date = [json.loads(item['value']['S']) for item in result['Items']]
    stats = sum_results(stats_by_date, ignored_keys={'account_id', 'date_id'})

    return {
        'statusCode': 200,
        'body': json.dumps(stats),
    }


def sum_results(results_list, ignored_keys):
    sum_ = defaultdict(lambda: 0)
    for result in results_list:
        for key, value in result.items():
            if key in ignored_keys:
                continue
            sum_[key] += int(value)

    return dict(sum_)
