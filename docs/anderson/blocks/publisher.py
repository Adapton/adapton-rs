"""Check the byte-block History side log on a small trace with no timed runs."""
import json
import subprocess
import sys

# Revisit block 1. Second batch restores byte 1 and leaves it unchanged.
edits = [5,0, 2,3, 5,9, 1,7, 1,3, 1,98]
cmd = [sys.argv[1],'--batch','trace','0','4','3',*map(str,edits)]
h = json.loads(subprocess.check_output(cmd,input=b'abcdefgh'))
events = h['standing']
assert [e['op'] for e in events] == ['create','value']+['publish','stabilize','value']*2
assert all(e['region']==1 for e in events)
assert [e['metaTime'] for e in events] == sorted(e['metaTime'] for e in events)
for e in events:
    e.pop('metaTime')  # Region clock allocation occurs at different times in the ports.
assert events[0] == dict(op='create',region=1,writer=1,length=8,width=4)
assert events[2] == dict(op='publish',region=1,writer=1,positions=[5,2,5],blocks=[1,0],unchanged=[])
assert events[5] == dict(op='publish',region=1,writer=1,positions=[1,1,1],blocks=[0],unchanged=[0])
print(json.dumps(events,indent=2,sort_keys=True))
