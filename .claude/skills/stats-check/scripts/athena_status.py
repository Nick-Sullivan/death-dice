"""Outcome of the Athena queries an analytics workgroup ran recently (a backfill runs one per date).
A failed query leaves that date out of the cache without any other error. Usage:
athena_status.py WORKGROUP [MINUTES]   e.g. athena_status.py DeathDiceStageAnalytics 15"""

import datetime
import sys
from collections import Counter

import boto3

wg = sys.argv[1]
minutes = int(sys.argv[2]) if len(sys.argv) > 2 else 15
athena = boto3.client('athena', region_name='ap-southeast-2')
cutoff = datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(minutes=minutes)
recent = []
for page in athena.get_paginator('list_query_executions').paginate(WorkGroup=wg):
    ex = (
        athena.batch_get_query_execution(QueryExecutionIds=page['QueryExecutionIds'])['QueryExecutions']
        if page['QueryExecutionIds']
        else []
    )
    new = [e for e in ex if e['Status']['SubmissionDateTime'] > cutoff]
    recent += new
    if len(new) < len(ex):
        break
print(
    dict(Counter(e['Status']['State'] for e in recent)),
    f"scanned {sum(e['Statistics'].get('DataScannedInBytes', 0) for e in recent) / 1e6:.2f} MB",
)
for e in recent:
    if e['Status']['State'] != 'SUCCEEDED':
        print(' ', e['Status'].get('StateChangeReason', '')[:250])
