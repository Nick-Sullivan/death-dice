from domain_models.commands import CreateGameCommand
from mediator import mediator

from ..session import FORBIDDEN, connection_session_id


def create_game(event, context):
    session_id = connection_session_id(event)  # not the body's sessionId: see api/session.py
    print(f'session_id: {session_id}')
    if session_id is None:
        return FORBIDDEN
    mediator.send(CreateGameCommand(session_id))
    return {'statusCode': 200}
