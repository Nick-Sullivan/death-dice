from domain_models.commands import StartSpectatingCommand
from mediator import mediator

from ..session import FORBIDDEN, connection_session_id


def start_spectating(event, context):
    session_id = connection_session_id(event)  # not the body's sessionId: see api/session.py
    print(f'session_id: {session_id}')
    if session_id is None:
        return FORBIDDEN
    mediator.send(StartSpectatingCommand(session_id))
    return {'statusCode': 200}
