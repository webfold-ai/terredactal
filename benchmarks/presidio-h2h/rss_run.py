# Runs a command, forwards its stdout/stderr, and reports wall time, CPU time and peak RSS of the child.
import resource, subprocess, sys, time
t = time.perf_counter()
p = subprocess.run(sys.argv[1:])
wall = time.perf_counter() - t
ru = resource.getrusage(resource.RUSAGE_CHILDREN)
print(f"WALL_S {wall:.3f} MAXRSS_KB {ru.ru_maxrss} CPU_S {ru.ru_utime + ru.ru_stime:.3f} EXIT {p.returncode}", file=sys.stderr)
sys.exit(p.returncode)
