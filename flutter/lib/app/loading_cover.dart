import 'dart:async';

import 'package:death_dice/app/theme.dart';
import 'package:flutter/material.dart';

/// The icon with its dice rolling (drawn by tool/icon.mjs).
class LoadingDice extends StatelessWidget {
  const LoadingDice({super.key, required this.size});

  static const rolling = AssetImage('assets/images/loading.gif');

  /// The animation's first frame, shown until the animation has loaded.
  static const still = AssetImage('assets/images/loading.png');

  final double size;

  /// Loads the still picture, so it's there in the app's first frame. Not the
  /// animation: Flutter only delivers one of those once the app is drawing, so
  /// waiting for it before `runApp` waits for ever.
  static Future<void> precache() {
    final done = Completer<void>();
    final stream = still.resolve(ImageConfiguration.empty);
    late final ImageStreamListener listener;
    void finish() {
      if (done.isCompleted) return;
      done.complete();
      stream.removeListener(listener);
    }

    listener = ImageStreamListener(
      (info, _) {
        info.dispose();
        finish();
      },
      onError: (_, _) => finish(), // start without it
    );
    stream.addListener(listener);
    return done.future.timeout(const Duration(seconds: 1), onTimeout: () {});
  }

  @override
  Widget build(BuildContext context) => Image(
    image: rolling,
    width: size,
    height: size,
    filterQuality: FilterQuality.medium,
    semanticLabel: 'Loading',
    frameBuilder: (context, dice, frame, _) => frame != null
        ? dice
        : Image(
            image: still,
            width: size,
            height: size,
            filterQuality: FilterQuality.medium,
          ),
  );
}

/// One loading screen over the whole app, from launch until there's something
/// to use: it stays put while the settings, the login and the game page load
/// under it, then fades away.
///
/// It looks exactly like Android's launch screen (`splash_icon.xml`: the
/// animation's first frame, the same size, on the same colour), so the dice
/// just start rolling.
class LoadingCover extends StatefulWidget {
  const LoadingCover({super.key, required this.loading, required this.child});

  static const fade = Duration(milliseconds: 300);

  final ValueNotifier<bool> loading;
  final Widget child;

  @override
  State<LoadingCover> createState() => _LoadingCoverState();
}

class _LoadingCoverState extends State<LoadingCover>
    with SingleTickerProviderStateMixin {
  late final AnimationController shown = AnimationController(
    vsync: this,
    duration: LoadingCover.fade,
    value: widget.loading.value ? 1 : 0,
  );

  @override
  void initState() {
    super.initState();
    widget.loading.addListener(_change);
  }

  @override
  void dispose() {
    widget.loading.removeListener(_change);
    shown.dispose();
    super.dispose();
  }

  void _change() => widget.loading.value ? shown.forward() : shown.reverse();

  @override
  Widget build(BuildContext context) {
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Stack(
        fit: StackFit.expand,
        children: [
          widget.child,
          AnimatedBuilder(
            animation: shown,
            builder: (context, cover) => shown.isDismissed
                ? const SizedBox.shrink()
                : IgnorePointer(
                    ignoring: !widget.loading.value,
                    child: FadeTransition(opacity: shown, child: cover),
                  ),
            child: const ColoredBox(
              color: Pixel.night,
              child: Center(child: LoadingDice(size: 192)),
            ),
          ),
        ],
      ),
    );
  }
}
