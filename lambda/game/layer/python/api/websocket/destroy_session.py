from domain_models.commands import DestroySessionCommand
from mediator import mediator

from ..session import FORBIDDEN, connection_session_id


def destroy_session(event, context):
    session_id = connection_session_id(event)  # not the body's sessionId: see api/session.py
    print(f'session_id: {session_id}')
    if session_id is None:
        return FORBIDDEN
    mediator.send(DestroySessionCommand(session_id))
    return {'statusCode': 200}
