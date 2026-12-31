"""Linux x86-64 thread CPU control for the paired filter workload."""
from pathlib import Path
import platform
import subprocess
import sys
import tempfile

assert (platform.system(),platform.machine())==('Linux','x86_64')
dest = Path(sys.argv[1])
assert not dest.exists()
driver = Path('adapton-bench/src/bin/filter44.rs')
text = driver.read_text().replace('#[path = "filter44/', '#[path = "' + str(driver.parent.resolve()) + '/filter44/')
assert text.count('time::Instant,') == 1
text = text.replace('time::Instant,','')
# timespec is two longs on this platform. CLOCK_THREAD_CPUTIME_ID is 3.
text += """
struct Instant(std::time::Duration);
impl Instant {
    fn now() -> Self {
        extern "C" { fn clock_gettime(id:i32, ts:*mut i64) -> i32; }
        let mut t=[0i64;2];
        assert_eq!(unsafe {clock_gettime(3,t.as_mut_ptr())},0);
        Instant(std::time::Duration::new(t[0] as u64,t[1] as u32))
    }
    fn elapsed(&self) -> std::time::Duration { Self::now().0 - self.0 }
}
"""
deps = Path('target/release/deps')
lib = max(deps.glob('libadapton_rs-*.rlib'),key=lambda p:p.stat().st_mtime)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp)/'thread44.rs'
    src.write_text(text)
    exe = Path(tmp)/'filter'
    subprocess.run(['rustc','--edition=2021','-O','-L',str(deps),'--extern',
                    'adapton_rs='+str(lib),str(src),'-o',str(exe)],check=True)
    sweep = Path(__file__).with_name('region.py').read_text()
    sweep = sweep.replace('target/release/filter44',str(exe))
    sweep = sweep.replace('[100000, 250000, 500000, 1000000]', '[100000]')
    sweep = sweep.replace("[('filter', 512), ('sum', 2048)]", "[('filter', 512)]")
    run = Path(tmp)/'run.py'
    run.write_text(sweep)
    subprocess.run([sys.executable,str(run),str(dest)],check=True)
