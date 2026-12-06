"""Build the lightweight play manifest from the refined gallery manifest."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / 'dist' / 'assets' / 'refined'
MOTIONS = {'idle', 'walk', 'dash', 'attack', 'ultimate', 'whirlwind', 'hit', 'knockback', 'down', 'dashAttack', 'jump', 'airAttack'}
source = json.loads((ROOT / 'manifest.json').read_text())
game = {key: source[key] for key in ('canvas', 'collision', 'dash')}
game['classes'] = {}
presets = {}
for role, sheet in source['classes'].items():
    directions = {}
    for direction, variant in sheet['directions'].items():
        actions = {}
        for motion, action in variant['actions'].items():
            if motion not in MOTIONS:
                continue
            packed = {key: action[key] for key in ('name', 'sheet', 'fxSheet') if key in action}
            packed['frames'] = []
            for frame in action['frames']:
                boxes = frame['boxes']
                key = json.dumps(boxes, sort_keys=True, separators=(',', ':'))
                index = presets.setdefault(key, len(presets))
                entry = {'ms': frame['ms'], 'boxes': index}
                if frame.get('fx'):
                    entry['fx'] = True
                packed['frames'].append(entry)
            actions[motion] = packed
        directions[direction] = {'master': variant['master'], 'actions': actions}
    game['classes'][role] = {'title': sheet['title'], 'directions': directions}
game['boxPresets'] = [json.loads(key) for key in presets]
target = ROOT / 'play-manifest.json'
temporary = target.with_suffix('.tmp')
temporary.write_text(json.dumps(game, ensure_ascii=False, separators=(',', ':')) + '\n')
temporary.replace(target)
