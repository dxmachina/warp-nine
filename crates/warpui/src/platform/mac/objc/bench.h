// Hidden windows for a benchmark build.
//
// A benchmark build runs beside the terminal someone is working in, so in hidden
// mode its windows must never be shown, become key, or activate the app. Without
// WARP_BENCH (every shipping build) the checks below are constant NO and compile away.

#ifdef WARP_BENCH
#import <AppKit/AppKit.h>

extern BOOL warpBenchHidden;
#define WARP_BENCH_HIDDEN (warpBenchHidden)

// YES when `WARP_BENCH_NO_FOCUS` is set: the window is shown as usual, but the app never
// activates itself and ends the run if the system activates it. For checking that the
// visible copy draws without taking the keyboard from the person at the machine.
BOOL warp_bench_no_focus(void);
#define WARP_BENCH_NO_ACTIVATE (warpBenchHidden || warp_bench_no_focus())

// Puts the window in the window list without showing it or giving it focus.
void warp_bench_order_in(NSWindow *window);
#else
#define WARP_BENCH_HIDDEN (NO)
#define WARP_BENCH_NO_ACTIVATE (NO)
#endif
