// Emscripten JS library for ShineWeb.
mergeInto(LibraryManager.library, {
  shine_web_resize: function() {
    window.dispatchEvent(new Event('resize'));
  },
  // The virtual Shine.toml disappears when the page reloads.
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
