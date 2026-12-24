# Cortex (Electron) and rustyCortex compared

`docs/BENCHMARK.md` = this text + the output of `rusty-bench --report results.json`; the raw data lie in `docs/benchmark/`.

## Question and method

Does the native version answer faster than Cortex 2.0.3 in daily use? Both apps are measured by the same program from the outside: `rusty-bench` starts the real app, sends real key and mouse events (`SendInput`) and watches a small part of the desktop until the result is painted. Windows reports the time at which each new desktop picture was presented (DXGI desktop duplication); where that is missing the screen is copied again and again, which is coarser. The results say which of the two was used. Nothing inside either app is used, so no app can report flattering numbers about itself.

- **Same conditions**: Cortex is built from the unchanged commit `268d035` (packaged, not from source), rustyCortex is the portable build of the same run. Same machine, one after the other, same generated project (5,000+ lines in the open file), same settings (dark theme, same font size, spelling and suggestions on, auto-compile off), same window sizes, own empty home folder per start.
- **Order**: old, new, new, old, … so that slow changes of the machine hit both. One extra start of each app before that only fills the caches and is listed separately ("first start").
- **Start-up**: process start → window visible → Home painted (99 % of the final picture of the list area). Both apps start on Home; the project is then opened by a click on the same place (→ editor text painted).
- **Typing**: a letter in the middle of the long file → pixels in the cell right of the caret change; about 130 ms between keys with human-like scatter. The next key waits until the last one is visible. Spaces, line changes and deleting are not counted.
- **Typing during a compile**: the same while `Ctrl+S` compiles run again and again. Split by whether a TeX program ran at the moment of the key; the time just after it includes loading the new PDF.
- **Scrolling / tab switch**: one wheel step or releasing Ctrl after Ctrl+Tab → first changed pixel, and time until the picture is final (animations included).
- **Memory, CPU**: sum over all processes of the app, without TeX. Working sets count memory shared between processes several times, which puts Electron at a disadvantage; private bytes do not.
- **Statistics**: medians with quartiles, 95th percentile and the number of values and runs. Keys of one start are not independent, so the interval of the difference comes from a bootstrap that draws whole starts first. "No clear difference" means the interval includes 0, not that both are equal. Many quantities are compared at once and no correction is made: a single narrow result may be chance.
- **Check of the tool**: with a test program that answers after a known 30 or 90 ms the tool (with screen copies) reads 36.7 and 95.0 ms, i.e. differences are right to about 2 ms and 5–7 ms are drawing and looking.

## What the build machine can and cannot show

The GitHub runner has **no graphics card and no real monitor**. This matters more than anything else here:

- rustyCortex redraws its whole window with Direct3D 12. Without a GPU, Windows computes every pixel on the processor (WARP). An early trial needed about 11 ms + 130 ms per million pixels per frame, with 0.5 ms spent in the app itself. A PC with any GPU does this part in a fraction of the time. Counted on the runner (run 51654389925, window 1600 x 900, idle = blinking caret, 2 pictures per second):

  | Program | Renderer | CPU ms per picture (whole project window) | Idle, % of one core |
  |---|---|---|---|
  | rustyCortex | WARP (what Windows offers without a GPU) | about 1500 | 306 |
  | technology spike, much simpler picture | WARP | about 690 | 0 (no blinking) |
  | rustyCortex | SwiftShader | about 450 | 112 |
  | rustyCortex | Mesa llvmpipe | about 50 | 12 |
  | rustyCortex | Mesa lavapipe | about 40 | 7 |

  One session each, 8 pictures or more per value. The same program and the same picture cost about 30 times more with WARP than with Mesa, so the slowness on the runner is that of the renderer; the app needs about twice as much as the spike (probably because it paints more areas over each other; not examined). Both waiting settings of the surface cost the same. **Consequence: rustyCortex is slow on a machine without a graphics chip (virtual machine, some remote desktops), and its blinking caret alone keeps the processor busy there.** How it behaves with a real graphics chip was not measured here.
- Electron falls back to its own software drawing, which only redraws the changed part. The runner therefore favours Cortex for typing, scrolling and everything else that is painted.
- So the **times until painted on the runner are not a forecast for a real PC**, in neither direction. Two window sizes are measured to show how much depends on the number of pixels, and CPU time per key is listed beside the latency (it also contains the software drawing).
- Not comparable or not measured: delay of keyboard and monitor, vertical sync of a real screen, battery use, touchpad scrolling, very large PDFs. TeX itself is the same program for both and does not get faster.

For an answer that counts, run it on your own PC (about 25 minutes; it takes over keyboard focus and mouse, and works only on its own temporary project):

```powershell
.\rusty-bench.exe --out bench
```

