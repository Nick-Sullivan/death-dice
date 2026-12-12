import json

from domain_models.commands import JoinGameCommand
from mediator import mediator

from ..session import FORBIDDEN, connection_session_id


def join_game(event, context):
    request = json.loads(event['body'])
    game_id = request['data']['gameId'].upper()
    session_id = connection_session_id(event)  # not the body's sessionId: see api/session.py
    print(f'session_id: {session_id}')
    if session_id is None:
        return FORBIDDEN
    mediator.send(JoinGameCommand(session_id, game_id))
    return {'statusCode': 200}
