import os
import sys

os.environ['IS_LOCAL'] = 'True'
os.environ['RIGGED_DICE_ENABLED'] = 'true'  # tests use rigged nicknames for predictable rolls
sys.path.append('lambda/game/handler/')
sys.path.append('lambda/game/layer/python/')
sys.path.append('lambda/history/layer/python/')
