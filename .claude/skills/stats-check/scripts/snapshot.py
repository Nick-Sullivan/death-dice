"""Saves every account's total from a stats table, as {account: counts}, for expected.py or a comparison.

Usage: snapshot.py TABLE OUT.json"""

import json
import sys

import boto3

table, out = sys.argv[1:3]
pages = (
    boto3.client('dynamodb', region_name='ap-southeast-2')
    .get_paginator('scan')
    .paginate(TableName=table, FilterExpression='sk = :total', ExpressionAttributeValues={':total': {'S': 'total'}})
)
totals = {i['account_id']['S']: json.loads(i['value']['S']) for p in pages for i in p['Items']}
job = totals.pop('#job', {})
json.dump({a: t['progress']['counts'] for a, t in totals.items()}, open(out, 'w'), indent=2, sort_keys=True)
print(f'{len(totals)} accounts, up to {job.get("latest_processed_date", "no full replay yet")}')
