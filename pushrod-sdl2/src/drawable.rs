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

/// Tells the view of the current `OpenGL` context not to scale its contents when it is resized.
///
/// Until the next frame is presented, a larger window shows the old frame at its natural size
/// with the new area blank, and a smaller one clips it.  Does nothing when no `OpenGL` context is
/// current on this thread (another renderer is in use), and nothing at all on platforms other
/// than macOS.  Call it on the thread that created the renderer.
#[cfg(target_os = "macos")]
pub(crate) fn pin() {
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    /// `objc_msgSend` for a message without arguments that returns an object.
    type SendForObject = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    /// `objc_msgSend` for a message with one integer argument that returns nothing.
    type SendInteger = unsafe extern "C" fn(*mut c_void, *mut c_void, isize);

    // SAFETY: `objc_msgSend` must be called through a pointer with the signature of the method
    // it reaches: `+[NSOpenGLContext currentContext]` and `-[NSOpenGLContext view]` take no
    // arguments and return an object, and `-[NSView setLayerContentsPlacement:]` takes one
    // `NSInteger` and returns nothing.  The class is looked up by name, and every object is
    // checked for null before it is sent a message.
    unsafe {
        let class = objc_getClass(c"NSOpenGLContext".as_ptr());

        if class.is_null() {
            return;
        }

        let send_for_object: SendForObject =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        let context = send_for_object(class, sel_registerName(c"currentContext".as_ptr()));

        if context.is_null() {
            return;
        }

        let view = send_for_object(context, sel_registerName(c"view".as_ptr()));

        if view.is_null() {
            return;
        }

        let send_integer: SendInteger = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());

        send_integer(
            view,
            sel_registerName(c"setLayerContentsPlacement:".as_ptr()),
            PLACEMENT_TOP_LEFT,
        );
    }
}

/// Tells the window not to scale its contents when it is resized.
///
/// Only macOS needs it.
#[cfg(not(target_os = "macos"))]
pub(crate) fn pin() {}
