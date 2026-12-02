import { describe, it, expect } from 'vitest';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const runtime = require('./modules/java-runtime');

describe('Java runtime compatibility', () => {
  it('parses current, older, and single-number Java versions', () => {
    expect(runtime.parseJavaVersion('openjdk version "25.0.5" 2026-10-20')).toMatchObject({ major: 25, version: '25.0.5' });
    expect(runtime.parseJavaVersion('java version "1.8.0_442"')).toMatchObject({ major: 8 });
    expect(runtime.parseJavaVersion('openjdk 25 2025-09-16')).toMatchObject({ major: 25 });
    expect(runtime.parseJavaVersion('not a Java runtime')).toBeNull();
  });

  it('requires Java 25 for the newer Minecraft release scheme', () => {
    expect(runtime.requiredJavaMajor({ serverType: 'paper', version: '26.3' })).toBe(25);
    expect(runtime.requiredJavaMajor({ serverType: 'paper', version: '1.21.4' })).toBe(21);
    expect(runtime.requiredJavaMajor({ serverType: 'vanilla', version: '1.20.4' })).toBe(17);
    expect(runtime.requiredJavaMajor({ serverType: 'velocity', version: '4.3.0' })).toBe(25);
  });

  it('selects a compatible runtime rather than whichever java is on PATH', () => {
    const installed = [{ major: 21, path: 'java' }, { major: 25, path: 'managed-java' }];
    expect(runtime.chooseRuntime(installed, 25).path).toBe('managed-java');
    expect(runtime.chooseRuntime(installed, 21).path).toBe('java');
    expect(runtime.chooseRuntime(installed, 0, true).major).toBe(25);
    expect(runtime.chooseRuntime(installed, 26)).toBeNull();
  });
});
