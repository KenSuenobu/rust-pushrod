// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Stops macOS from stretching the window's contents while the window is being resized.
//!
//! The window's contents live in a layer.  When the window changes size, macOS scales whatever
//! the layer last showed to fill the new size, until a frame of the new size replaces it.  During
//! a live resize the frames drawn mid-drag arrive slightly out of step with the window's edge, so
//! the contents are scaled, snapped back, and scaled again: they appear to bounce.  [`pin`] tells
//! the view to keep its contents at their natural size, anchored at the top left corner, instead.

/// `NSViewLayerContentsPlacementTopLeft`: contents keep their size and stay in the top left corner.
#[cfg(target_os = "macos")]
const PLACEMENT_TOP_LEFT: isize = 11;

/// Tells the views the renderer draws into not to scale their contents when they are resized.
///
/// Until the next frame is presented, a larger window shows the old frame at its natural size
/// with the new area blank, and a smaller one clips it.  Three sets of views are covered, because
/// each renderer presents through a different one:
///
/// * the view of the `OpenGL` context current on this thread (the `OpenGL` renderer);
/// * the view behind the renderer's Metal layer (the Metal renderer);
/// * the window's content view and the views directly inside it (the software renderer, whose
///   frames `SDL3` presents through a view of its own inside the content view).
///
/// Does nothing on platforms other than macOS.  Call it on the thread that created the renderer.
///
/// # Arguments
///
/// * `window` - The `SDL3` window; it must be alive.
/// * `renderer` - The window's `SDL3` renderer; it must be alive.
#[cfg(target_os = "macos")]
pub(crate) fn pin(
    window: *mut sdl3::sys::video::SDL_Window,
    renderer: *mut sdl3::sys::render::SDL_Renderer,
) {
    use sdl3::sys::properties::SDL_GetPointerProperty;
    use sdl3::sys::video::{SDL_GetWindowProperties, SDL_PROP_WINDOW_COCOA_WINDOW_POINTER};
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    /// `objc_msgSend` for a message without arguments that returns an object.
    type SendForObject = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    /// `objc_msgSend` for a message without arguments that returns an unsigned integer.
    type SendForCount = unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize;
    /// `objc_msgSend` for a message with one unsigned integer argument that returns an object.
    type SendIndex = unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void;
    /// `objc_msgSend` for a message with one integer argument that returns nothing.
    type SendInteger = unsafe extern "C" fn(*mut c_void, *mut c_void, isize);

    // SAFETY: `objc_msgSend` must be called through a pointer with the signature of the method
    // it reaches.  `-[CALayer delegate]`, `+[NSOpenGLContext currentContext]`,
    // `-[NSOpenGLContext view]`, `-[NSWindow contentView]` and `-[NSView subviews]` take no
    // arguments and return an object; `-[NSArray count]` returns an `NSUInteger`;
    // `-[NSArray objectAtIndex:]` takes one `NSUInteger` and returns an object; and
    // `-[NSView setLayerContentsPlacement:]` takes one `NSInteger` and returns nothing.  The
    // window and renderer are alive (the caller's contract), the class is looked up by name,
    // and every object is checked for null before it is sent a message.  The delegate of the
    // layer `SDL3` creates for Metal is the view that layer backs.  The window's Cocoa property is
    // its `NSWindow`, or the null default with another video driver.
    unsafe {
        let send_for_object: SendForObject =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let send_for_count: SendForCount =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let send_index: SendIndex = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let send_integer: SendInteger = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let set_placement = sel_registerName(c"setLayerContentsPlacement:".as_ptr());
        let place = |view: *mut c_void| {
            if !view.is_null() {
                send_integer(view, set_placement, PLACEMENT_TOP_LEFT);
            }
        };

        // The `OpenGL` renderer.
        let class = objc_getClass(c"NSOpenGLContext".as_ptr());

        if !class.is_null() {
            let context = send_for_object(class, sel_registerName(c"currentContext".as_ptr()));

            if !context.is_null() {
                place(send_for_object(context, sel_registerName(c"view".as_ptr())));
            }
        }

        // The Metal renderer.
        let layer = sdl3::sys::render::SDL_GetRenderMetalLayer(renderer);

        if !layer.is_null() {
            place(send_for_object(
                layer,
                sel_registerName(c"delegate".as_ptr()),
            ));
        }

        // The content view and the views inside it, which covers the software renderer.
        let ns_window = SDL_GetPointerProperty(
            SDL_GetWindowProperties(window),
            SDL_PROP_WINDOW_COCOA_WINDOW_POINTER,
            std::ptr::null_mut(),
        );

        if ns_window.is_null() {
            return;
        }

        let content = send_for_object(ns_window, sel_registerName(c"contentView".as_ptr()));

        if content.is_null() {
            return;
        }

        place(content);

        let children = send_for_object(content, sel_registerName(c"subviews".as_ptr()));

        if children.is_null() {
            return;
        }

        let object_at = sel_registerName(c"objectAtIndex:".as_ptr());

        for index in 0..send_for_count(children, sel_registerName(c"count".as_ptr())) {
            place(send_index(children, object_at, index));
        }
    }
}

/// Tells the window not to scale its contents when it is resized.
///
/// Only macOS needs it.
///
/// # Arguments
///
/// * `window` - The `SDL3` window; unused.
/// * `renderer` - The window's `SDL3` renderer; unused.
#[cfg(not(target_os = "macos"))]
pub(crate) fn pin(
    window: *mut sdl3::sys::video::SDL_Window,
    renderer: *mut sdl3::sys::render::SDL_Renderer,
) {
    let _ = (window, renderer);
}
