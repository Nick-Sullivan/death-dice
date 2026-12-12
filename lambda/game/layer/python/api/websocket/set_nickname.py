import json

from domain_models.commands import SetNicknameCommand
from mediator import mediator

from ..session import FORBIDDEN, connection_session_id


def set_nickname(event, context):
    connection_id = event['requestContext']['connectionId']
    request = json.loads(event['body'])
    nickname = request['data']['nickname']
    session_id = connection_session_id(event)  # not the body's sessionId: see api/session.py
    account_id = request['data'].get('accountId')
    print(f'connection_id: {connection_id}')
    print(f'session_id: {session_id}')
    if session_id is None:
        return FORBIDDEN
    mediator.send(SetNicknameCommand(session_id, account_id, nickname))
    return {'statusCode': 200}
