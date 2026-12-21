"""Logs Insights summaries of the game backend's per-request timing lines (Router::handle logs one
JSON line per request). Usage: timings.py START END [LOGGROUP...]
  timings.py 2026-12-21T20:52:00+10:30 2026-12-21T21:00:00+10:30 /aws/lambda/DeathDiceStage-Game
Prints markdown tables in the shape of docs/angus-migration/timings.md."""

import sys
import time
from datetime import datetime

import boto3

start, end = (int(datetime.fromisoformat(a).timestamp()) for a in sys.argv[1:3])
groups = sys.argv[3:] or ['/aws/lambda/DeathDiceStage-Game']
logs = boto3.client('logs', region_name='ap-southeast-2')
R = 'filter message = "request" '
Q = {
    'All requests, by cold/warm (ms)': (
        R + '| stats count(*) as n, pct(total_ms,50) as p50, pct(total_ms,95) as p95, max(total_ms) as max_ms,'
        ' avg(store_ms) as db_ms, avg(notify_ms) as send_ms by cold | sort cold desc'
    ),
    'Warm requests by route (ms)': (
        R + '| filter cold = 0 | stats count(*) as n, pct(total_ms,50) as p50, pct(total_ms,95) as p95,'
        ' max(total_ms) as max_ms, avg(store_calls) as db_calls, avg(store_ms) as db_ms,'
        ' avg(recipients) as msgs, avg(notify_ms) as send_ms by route | sort n desc'
    ),
    'Cold requests by route (ms)': (
        R + '| filter cold = 1 | stats count(*) as n, pct(total_ms,50) as p50, max(total_ms) as max_ms'
        ' by route | sort n desc'
    ),
    'Lambda platform': (
        'filter type = "platform.report" | stats count(*) as invocations,'
        ' sum(ispresent(record.metrics.initDurationMs)) as cold_starts,'
        ' avg(record.metrics.initDurationMs) as init_avg_ms, max(record.metrics.maxMemoryUsedMB) as max_memory_mb'
    ),
    'Retries': (
        R + '| stats count(*) as requests, sum(retries > 0) as retried, sum(retries) as total_retries,'
        ' max(retries) as most_in_one by route | sort total_retries desc'
    ),
    'Non-200': R + '| filter status != "200" | stats count(*) as n by route, status, error',
}


def cell(value):
    """Numbers to one decimal place, whole numbers without one; anything else as it is."""
    try:
        n = round(float(value), 1)
    except ValueError:
        return value
    return str(int(n)) if n.is_integer() else str(n)


for title, q in Q.items():
    qid = logs.start_query(logGroupNames=groups, startTime=start, endTime=end, queryString=q, limit=100)['queryId']
    while (r := logs.get_query_results(queryId=qid))['status'] in ('Scheduled', 'Running'):
        time.sleep(1)
    print(f'\n### {title}\n')
    rows = [{f['field']: f['value'] for f in row} for row in r['results']]
    if not rows:
        print('(none)')
        continue
    cols = list(rows[0])
    print('| ' + ' | '.join(cols) + ' |')
    print('|' + '---|' * len(cols))
    for row in rows:
        print('| ' + ' | '.join(cell(row.get(c, '')) for c in cols) + ' |')
