// Emscripten JS library for ShineWeb.
mergeInto(LibraryManager.library, {
  shine_web_resize: function() {
    window.dispatchEvent(new Event('resize'));
  },
  // Fallback and one-time migration for welcome_win before /persistent/Shine.toml exists.
  shine_web_get_welcome: function(defaultShow) {
    try {
      var value = localStorage.getItem('ShineNative.player.welcome_win');
      if (value === '0' || value === '1') return Number(value);
    } catch (e) {
      console.warn('ShineWeb: cannot read welcome preference', e);
    }
    return defaultShow;
  },
  shine_web_set_welcome: function(show) {
    try {
      localStorage.setItem('ShineNative.player.welcome_win', String(show));
    } catch (e) {
      console.warn('ShineWeb: cannot save welcome preference', e);
    }
  },
  $shineWebStorage__deps: ['$FS', '$IDBFS', '$addRunDependency', '$removeRunDependency', '$addOnPreRun'],
  $shineWebStorage__postset: 'shineWebStorage.init();',
  $shineWebStorage: {
    mountPoint: '/persistent',
    mounted: false,
    syncing: false,
    dirty: false,
    init: function() {
      addOnPreRun(function() {
        try {
          FS.mkdir('/persistent');
        } catch (e) {}
        if (typeof indexedDB === 'undefined') {
          console.warn('ShineWeb: IndexedDB unavailable, using volatile storage');
          return;
        }
        try {
          FS.mount(IDBFS, {}, '/persistent');
          shineWebStorage.mounted = true;
        } catch (e) {
          console.warn('ShineWeb: IDBFS mount failed, using volatile storage', e);
          return;
        }
        addRunDependency('shine-idbfs-sync');
        var finished = false;
        var finish = function(err) {
          if (finished) return;
          finished = true;
          clearTimeout(timer);
          if (err) {
            console.warn('ShineWeb: failed to restore persistent storage', err);
          }
          removeRunDependency('shine-idbfs-sync');
        };
        var timer = setTimeout(function() {
          console.warn('ShineWeb: timed out restoring persistent storage');
          finish(null);
        }, 5000);
        FS.syncfs(true, finish);
        var flushOnLeave = function() {
          if (shineWebStorage.mounted && shineWebStorage.dirty) {
            shineWebStorage.sync();
          }
        };
        window.addEventListener('pagehide', flushOnLeave);
        document.addEventListener('visibilitychange', function() {
          if (document.visibilityState === 'hidden') flushOnLeave();
        });
      });
    },
    sync: function() {
      if (!shineWebStorage.mounted) return;
      if (shineWebStorage.syncing) {
        shineWebStorage.dirty = true;
        return;
      }
      shineWebStorage.syncing = true;
      shineWebStorage.dirty = false;
      FS.syncfs(false, function(err) {
        if (err) {
          console.warn('ShineWeb: failed to persist storage', err);
        }
        shineWebStorage.syncing = false;
        if (shineWebStorage.dirty) {
          shineWebStorage.sync();
        }
      });
    }
  },
  shine_web_sync_fs__deps: ['$shineWebStorage'],
  shine_web_sync_fs: function() {
    shineWebStorage.sync();
  },
  shine_web_video_open__deps: ['$FS'],
  shine_web_video_open: function(pathPtr) {
    var path = UTF8ToString(pathPtr);
    if (Module._shineVideoClose) {
      Module._shineVideoClose();
    }
    var bytes;
    try {
      bytes = FS.readFile(path);
    } catch (e) {
      console.error('ShineWeb: failed to read video ' + path, e);
      return 0;
    }
    var blob = new Blob([bytes], { type: 'video/webm' });
    var url = URL.createObjectURL(blob);
    var video = document.createElement('video');
    var canvas = Module.canvas;
    var rect = canvas.getBoundingClientRect();
    video.src = url;
    video.playsInline = true;
    video.autoplay = true;
    video.controls = false;
    video.style.position = 'fixed';
    video.style.left = rect.left + 'px';
    video.style.top = rect.top + 'px';
    video.style.width = rect.width + 'px';
    video.style.height = rect.height + 'px';
    video.style.background = '#000';
    video.style.objectFit = 'contain';
    video.style.zIndex = '10';
    video.style.pointerEvents = 'none';
    var state = { video: video, url: url, done: false };
    var syncRect = function() {
      var r = canvas.getBoundingClientRect();
      video.style.left = r.left + 'px';
      video.style.top = r.top + 'px';
      video.style.width = r.width + 'px';
      video.style.height = r.height + 'px';
    };
    video.addEventListener('ended', function() { state.done = true; });
    video.addEventListener('error', function(e) {
      console.error('ShineWeb: video playback error', e);
      state.done = true;
    });
    window.addEventListener('resize', syncRect);
    document.body.appendChild(video);
    var p = video.play();
    if (p && p.catch) {
      p.catch(function(e) {
        console.warn('ShineWeb: autoplay blocked, muting video', e);
        video.muted = true;
        video.play().catch(function() { state.done = true; });
      });
    }
    Module._shineVideo = state;
    Module._shineVideoClose = function() {
      window.removeEventListener('resize', syncRect);
      if (state.video) {
        try { state.video.pause(); } catch (_) {}
        if (state.video.parentNode) state.video.parentNode.removeChild(state.video);
      }
      if (state.url) URL.revokeObjectURL(state.url);
      Module._shineVideo = null;
      Module._shineVideoClose = null;
    };
    return 1;
  },
  shine_web_video_poll: function() {
    if (!Module._shineVideo || Module._shineVideo.done) {
      return 0;
    }
    return 1;
  },
  shine_web_video_close: function() {
    if (Module._shineVideoClose) {
      Module._shineVideoClose();
    }
  }
});
