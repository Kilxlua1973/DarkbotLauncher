import { describe, expect, it } from 'vitest';
import { formatEnv, isDangerousArg, joinArgs, memoryRange, minFor, parseEnv, splitArgs } from './instance';

describe('instance helpers', () => {
  it('splits and joins JVM arguments with quotes', () => {
    expect(splitArgs('-Xss1M  "-Dname=a b"   -XX:+UseG1GC')).toEqual(['-Xss1M', '-Dname=a b', '-XX:+UseG1GC']);
    expect(splitArgs("  '-Dx=1 2'  ")).toEqual(['-Dx=1 2']);
    expect(splitArgs('')).toEqual([]);
    expect(splitArgs(joinArgs(['-Da=b c', '-X']))).toEqual(['-Da=b c', '-X']);
    expect(splitArgs(joinArgs(['-Dx="a"', "-Dk='v w'"]))).toEqual(['-Dx="a"', "-Dk='v w'"]);
    expect(isDangerousArg('@args.txt')).toBe(true);
    expect(isDangerousArg('-XX:VMOptionsFile=x')).toBe(true);
  });
  it('environment lines', () => {
    expect(parseEnv('A=1\n\nbad\n B = x=y\n=nokey')).toEqual({ A: '1', B: ' x=y' });
    expect(formatEnv({ A: '1', B: '2' })).toBe('A=1\nB=2');
  });
  it('dangerous arguments and memory limits', () => {
    expect(isDangerousArg('-javaagent:x.jar')).toBe(true);
    expect(isDangerousArg('-XX:OnOutOfMemoryError=kill')).toBe(true);
    expect(isDangerousArg('-XX:+UseG1GC')).toBe(false);
    expect(memoryRange(16 * 1024)).toEqual({ min: 512, max: 16 * 1024 });
    expect(memoryRange(0)).toEqual({ min: 512, max: 16 * 1024 });
    expect(memoryRange(128 * 1024).max).toBe(64 * 1024);
    expect(minFor(4096)).toBe(1024);
    expect(minFor(1024)).toBe(512);
  });
});

describe('isStableVersion', () => {
  it('pre-release part only, not the build part', async () => {
    const { isStableVersion } = await import('./versions');
    expect(isStableVersion('0.30.2')).toBe(true);
    expect(isStableVersion('0.10.6+build.214')).toBe(true);
    expect(isStableVersion('0.30.0-beta.2')).toBe(false);
    expect(isStableVersion('0.17.5+mixin-0.8')).toBe(true);
  });
});
