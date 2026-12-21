"""Totals per account from a stats cache table, as /statistics would sum them. Usage: snapshot.py TABLE OUT.json"""

import json
import sys
from collections import defaultdict

import boto3

db = boto3.client('dynamodb', region_name='ap-southeast-2')
totals = defaultdict(lambda: defaultdict(int))
for page in db.get_paginator('scan').paginate(TableName=sys.argv[1]):
    for item in page['Items']:
        for k, v in json.loads(item['value']['S']).items():
            if k not in ('account_id', 'date_id'):
                totals[item['account_id']['S']][k] += int(v)
json.dump(totals, open(sys.argv[2], 'w'), indent=1, sort_keys=True)
print(len(totals), 'accounts')
