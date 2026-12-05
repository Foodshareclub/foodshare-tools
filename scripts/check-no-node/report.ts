/**
 * Output for the Node.js guard.
 *
 * One place owns the final report: what a green run prints, and what a
 * failing run prints, and the exit code that carries the verdict. The
 * checks decide what is a violation; this module decides how it is said.
 */

import type { Violation } from "./config.ts";

/** Print the guard's report and exit: 1 on violations, 0 otherwise. */
export function reportViolations(violations: Violation[], filesCount: number): void {
  if (violations.length > 0) {
    console.error("❌ Node.js usage found in the toolchain:\n");
    for (const violation of violations) {
      console.error(`  ${violation.file}:${violation.line}`);
      console.error(`    ${violation.text}`);
      console.error(`    → ${violation.reason}\n`);
    }
    console.error(`${violations.length} violation(s) across ${filesCount} scanned file(s).`);
    process.exit(1);
  }

  console.log(`✅ No Node.js usage in the toolchain (${filesCount} file(s) scanned)`);
}
