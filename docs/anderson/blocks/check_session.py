"""Quick check of packed sessions against full scans and legacy argv replay."""
import struct
import subprocess
import sys
from touch import hash_bytes


def check(driver):
    data = bytes(range(64))
    # Duplicate addresses, no-op writes, multiple blocks, and reverse assignments.
    changes = [(3,125),(3,234),(3,0),(4,18),(63,11),(63,11),(0,1),(5,7)]
    current = bytearray(data)
    undo = []
    for i,v in changes:
        undo.append((i,current[i]))
        current[i]=v
    edits = changes+undo[::-1]
    current = bytearray(data)
    expected = [hash_bytes(current)]
    for t,(i,v) in enumerate(edits,1):
        current[i] = v
        if t%4==0:
            expected.append(hash_bytes(current))
    assert current==data
    packed = data+b''.join(struct.pack('<I',i<<8|v) for i,v in edits)
    args = [str(x) for edit in edits for x in edit]
    for mode in ['fresh','region','buffered','copy-buffered','adapter']:
        for wire in (True,False):
            cmd=[driver,'--batch',('session-' if wire else '')+mode,'0','8','4']
            cmd.extend([str(len(data))] if wire else args)
            raw=subprocess.check_output(cmd,input=packed if wire else data)
            assert [int(row.split(b',')[1]) for row in raw.splitlines()]==expected,cmd[:6]


if __name__=='__main__':
    check(sys.argv[1])
