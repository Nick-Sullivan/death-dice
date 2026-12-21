"""Identity and TTL probes against an environment's live game backend. Read-only apart from one
throwaway session, which it destroys. Usage: probes.py [stage|production]

Checks:
- /statistics refuses calls with no token or a forged token (401 from the Cognito authorizer);
- setNickname with someone else's accountId and no idToken sets the nickname but no account;
- that session item has expires_at about 24 h ahead;
- TTL is enabled on both game tables.
"""

import asyncio
import json
import sys
import time
import urllib.error
import urllib.request

import boto3
import websockets

ENV = sys.argv[1] if len(sys.argv) > 1 else 'stage'
PREFIX = {'stage': 'DeathDiceStage', 'production': 'DeathDice'}[ENV]
REGION = 'ap-southeast-2'

v2 = boto3.client('apigatewayv2', region_name=REGION)
ws_api = next(a for a in v2.get_apis()['Items'] if a['Name'] == PREFIX)
ws_stage = v2.get_stages(ApiId=ws_api['ApiId'])['Items'][0]['StageName']
WS_URL = f"{ws_api['ApiEndpoint']}/{ws_stage}"
rest = next(
    a
    for a in boto3.client('apigateway', region_name=REGION).get_rest_apis()['items']
    if a['name'] == f'{PREFIX}Analytics'
)
STATS_URL = f"https://{rest['id']}.execute-api.{REGION}.amazonaws.com/v1/statistics"
db = boto3.client('dynamodb', region_name=REGION)
failures = []


def check(ok, what):
    print(('ok    ' if ok else 'FAIL  ') + what)
    if not ok:
        failures.append(what)


def stats_status(token):
    headers = {'Content-Type': 'application/json'} | ({'Authorization': token} if token else {})
    req = urllib.request.Request(STATS_URL, data=b'{"account_id": "someone-else"}', headers=headers, method='POST')
    try:
        return urllib.request.urlopen(req).status
    except urllib.error.HTTPError as e:
        return e.code


async def reply(ws, action):
    while True:
        m = json.loads(await asyncio.wait_for(ws.recv(), 10))
        if m.get('action') == action:
            return m


async def spoof():
    async with websockets.connect(WS_URL) as ws:
        await ws.send(json.dumps({'action': 'getSession'}))
        session_id = (await reply(ws, 'getSession'))['data']
        await ws.send(
            json.dumps(
                {'action': 'setNickname', 'data': {'nickname': 'ProbeTest', 'accountId': 'spoofed-account-probe'}}
            )
        )
        m = await reply(ws, 'setNickname')
        check(
            m.get('data', {}).get('nickname') == 'ProbeTest' and 'error' not in m,
            'spoofed setNickname still sets the nickname',
        )
        item = db.get_item(TableName=PREFIX, Key={'id': {'S': session_id}})['Item']
        check(item.get('account_id', {}).get('NULL') is True, 'spoofed accountId is not attached')
        hours = (int(item.get('expires_at', {}).get('N', 0)) - time.time()) / 3600
        check(23.9 < hours < 24.1, f'session expires_at {hours:.2f} h ahead')
        await ws.send(json.dumps({'action': 'destroySession'}))
        await reply(ws, 'destroySession')


print(f'{ENV}: {WS_URL}  {STATS_URL}')
check(stats_status(None) == 401, '/statistics without a token is 401')
check(stats_status('eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJ4In0.c2ln') == 401, '/statistics with a forged token is 401')
asyncio.run(spoof())
for table in [PREFIX, f'{PREFIX}Websocket']:
    ttl = db.describe_time_to_live(TableName=table)['TimeToLiveDescription']
    check(ttl.get('TimeToLiveStatus') == 'ENABLED' and ttl.get('AttributeName') == 'expires_at', f'TTL on {table}')
sys.exit(1 if failures else 0)
