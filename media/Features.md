# Ghola feature gallery

The camera examples use prerecorded synthetic footage played into an isolated camera stream. The guided examples hold selected frames for each prompt. Synthetic webcam footage created with Grok.

[Watch or download the silent walkthrough](Ghola.mp4?raw=true)

## Camera and tracking

### Camera fit

Face forward and select Fit current face to set the identity.

![Front-facing synthetic camera preview beside a blue fitted head](screenshots/camera-fit.png)

### Camera overlay

Follow the projected mesh as the head turns in the mirrored feed.

![Cyan grid following the turned face over the camera image](screenshots/camera-overlay.png)

### Front view

Check where the mesh meets the brows, nose and jaw.

![Frontal camera overlay with the grid centred over the face](screenshots/front-view.png)

### Smile tracking

Watch how the grid follows the corners of the mouth.

![Live mesh over a closed-mouth smile](screenshots/smile-tracking.png)

### Freeze

Pause the overlay on one expression while the camera stays on.

![Frozen smile with Resume available under the image](screenshots/freeze.png)

### Wire opacity

Lower the wire opacity to inspect the lips through the grid.

![Faint grid at 24 percent opacity over the frozen smile](screenshots/wire-opacity.png)

### Resume

Resume the overlay when you finish checking alignment.

![Live camera overlay with Freeze available again](screenshots/resume.png)

### Fast motion

Use Fast to estimate movement from landmarks.

![Fast selected beneath the turned face and its matching mesh](screenshots/fast-motion.png)

### GMR direct fit

Switch to GMR for a slower direct fit.

![GMR selected in the expression menu beside a turned model](screenshots/gmr-direct-fit.png)

### Stop camera

Stop the stream to return to the fitted identity.

![Inactive camera with Use camera available again](screenshots/stop-camera.png)

## Samples and playback

### Portrait samples

Choose one of four synthetic portraits to inspect its fitted mesh.

![Third portrait highlighted next to its head mesh](screenshots/portrait-samples.png)

### Synthetic motion sample

Pause the sample to compare the original frame with the animated mesh.

![Paused head turn next to the matching blue mesh](screenshots/synthetic-motion-sample.png)

### Player wireframe

Hide the grid in the player to inspect the shaded face.

![Turned head with a smooth surface beside the source frame](screenshots/player-wireframe.png)

### Seek

Drag the playhead to compare a particular expression.

![Timeline positioned on a smile in the side-by-side player](screenshots/seek.png)

### Replay

Restart playback from the beginning of the clip.

![Player running near the start with Pause and Replay controls](screenshots/replay.png)

### Exit sample

Leave the player to return to the portrait you selected.

![Studio showing the third sample after leaving playback](screenshots/exit-sample.png)

## 3D viewer

### Rotate

Drag the angle control to inspect another view.

![Head turned 47 degrees with the angle slider below](screenshots/rotate.png)

### Zoom

Use plus and minus to change the viewing distance.

![Enlarged head above the zoom controls](screenshots/zoom.png)

### Wireframe

Toggle the grid to switch between topology and shading.

![Shaded face with Wireframe off](screenshots/wireframe.png)

### Transparency

Make the skin translucent to inspect the eyes and teeth.

![Teeth visible beneath the translucent surface](screenshots/transparency.png)

### Skin transparency slider

Adjust how much of the inner geometry shows through.

![Skin transparency set to 85 percent](screenshots/skin-transparency-slider.png)

### Reset view

Reset the angle and zoom together.

![Centred head with the angle back at zero](screenshots/reset-view.png)

## Photo and animation

### Photo fit

Choose a local portrait to fit its identity.

![Synthetic portrait labelled My photo beside a neutral fitted mesh](screenshots/photo-fit.png)

### Play motion

Apply the built-in animation to a fitted identity.

![Animated mesh beside the still portrait and Stop motion button](screenshots/play-motion.png)

### Expression strength

Adjust the expression slider or set it to zero for a neutral face.

![Expression strength set to 45 percent during motion](screenshots/expression-strength.png)

## Guided calibration

### Precision calibration

Start a five-view fit followed by two independent checks and five optional expressions.

![Precision introduction with the steps and camera start button](screenshots/precision-calibration.png)

### Live guidance

Follow the on-screen correction when a pose misses the target.

![Left turn prompt with turn and tilt targets for the frontal subject](screenshots/live-guidance.png)

### Cancel calibration

Cancel the session to return to the studio without applying a profile.

![Studio restored after cancelling the capture](screenshots/cancel-calibration.png)

### Steady hold

Keep the face inside the target until the hold meter fills.

![Frontal subject with the steady hold bar partially filled](screenshots/steady-hold.png)

### Frontal pose

Look straight ahead for the identity fit.

![Frontal pose captured inside the green oval above the pose meters](screenshots/frontal-pose.png)

### Left view

Turn to your left for the identity fit.

![Left view captured inside the green oval above the pose meters](screenshots/left-view.png)

### Right view

Turn to your right for the identity fit.

![Right view captured inside the green oval above the pose meters](screenshots/right-view.png)

### Chin up

Lift your chin for the identity fit.

![Chin up captured inside the green oval above the pose meters](screenshots/chin-up.png)

### Chin down

Lower your chin for the identity fit.

![Chin down captured inside the green oval above the pose meters](screenshots/chin-down.png)

### Left and down

Turn left and lower your chin for a separate check view.

![Left and down captured inside the green oval above the pose meters](screenshots/left-and-down.png)

### Right and up

Turn right and lift your chin for a separate check view.

![Right and up captured inside the green oval above the pose meters](screenshots/right-and-up.png)

### Smile

Smile to set the Fast smile range.

![Frontal subject smiling with lips together during Fast motion calibration](screenshots/smile.png)

### Open jaw

Lower the jaw while facing forward.

![Frontal subject with mouth open during Fast motion calibration](screenshots/open-jaw.png)

### Pursed lips

Purse the lips to calibrate the pucker motion.

![Frontal subject with pursed lips during Fast motion calibration](screenshots/pursed-lips.png)

### Blink

Close both eyes to capture the blink range.

![Frontal subject with both eyes shut during Fast motion calibration](screenshots/blink.png)

### Raised brows

Raise both eyebrows for the final expression.

![Frontal subject with raised eyebrows during Fast motion calibration](screenshots/raised-brows.png)

### Local fitting

Ghola turns off the camera while solving the shared identity.

![Camera off message above the local fitting progress](screenshots/local-fitting.png)

## Fit comparison and profiles

### Side by side

Compare Instant and Precision with the same neutral expression and scale.

![Two frontal wireframes with the scores and five captured Fast ranges](screenshots/side-by-side.png)

### Instant alone

Select A to inspect the frontal fit in isolation.

![Single Instant mesh with A selected](screenshots/instant-alone.png)

### Precision alone

Select B to inspect the shared five-view fit.

![Single Precision mesh with B selected](screenshots/precision-alone.png)

### Linked rotation

Rotate both fits together to compare their profiles.

![Two mesh faces turned by the same angle](screenshots/linked-rotation.png)

### Error breakdown

Inspect landmark error on each test view as a measure of 2D agreement.

![Expanded measurement details and rows for both check views](screenshots/error-breakdown.png)

### Save both fits

Save both identities in the current browser for later review.

![Saved in this browser confirmation below the comparison](screenshots/save-both-fits.png)

### Keep Precision

Apply the five-view fit in the current tab.

![Precision identity selected with Compare fits available](screenshots/keep-precision.png)

### Saved profile controls

Return to Precision to review or delete the stored pair.

![Review saved profile and Delete saved profile in the Precision dialog](screenshots/saved-profile-controls.png)

### Restore a profile

Review the stored fits before choosing which one to use.

![Restored pair of meshes with the delete action in the sidebar](screenshots/restore-a-profile.png)

### Delete a profile

Remove the stored pair while the comparison remains open in the tab.

![Comparison after deletion with Save both fits available again](screenshots/delete-a-profile.png)

### Use Instant

Apply the single-view fit without discarding the comparison.

![Instant identity selected above Compare fits](screenshots/use-instant.png)

### Reopen comparison

Return to the comparison to change the active fit.

![Reopened comparison with both neutral meshes](screenshots/reopen-comparison.png)

### Built-in Precision demo

This separate synthetic demo uses Sample 03 to show the comparison without camera access.

![Synthetic sample 03 comparison with two fitted heads](screenshots/built-in-precision-demo.png)

### Discard comparison

Leave the separate synthetic demo without applying either fit.

![Sample 03 restored after discarding its demo comparison](screenshots/discard-comparison.png)

## Auto Refine

### Auto Refine

Start from Camera overlay to check the lens and shared shape against seven views.

![Auto Refine introduction with the seven-pose procedure](screenshots/auto-refine.png)

### Diagonal checks

Reserve two new angles for checking candidate adjustments.

![Left and down captured at step six of seven](screenshots/diagonal-checks.png)

### Camera recommendation

Compare the original projection with the recommended camera adjustment.

![Original and camera-only meshes on the left and down check view](screenshots/camera-recommendation.png)

### Switch check angle

Review the other diagonal before accepting a change.

![Right and up view in both comparison panels](screenshots/switch-check-angle.png)

### Preview wire opacity

Reduce the comparison grid opacity to see the underlying features.

![Two camera projections with a lighter grid](screenshots/preview-wire-opacity.png)

### Regional errors

Review what the cheek, jaw and landmark numbers measure.

![Expanded error explanation beneath the regional comparison](screenshots/regional-errors.png)

### Camera and shape

Inspect the shape alternative even when Ghola recommends adjusting only the camera.

![Camera plus shape preview with Show recommendation available](screenshots/camera-and-shape.png)

### Show recommendation

Return to the recommended option before accepting it.

![Camera only highlighted with the accept action available](screenshots/show-recommendation.png)

### Discard refinement

Close the review to leave the current fit unchanged.

![Camera fit retained after dismissing the proposal](screenshots/discard-refinement.png)

### Accept refinement

Apply the recommended change in the current tab.

![Refined identity with Save refined fit and Undo refinement available](screenshots/accept-refinement.png)

### Save refinement

Save the refined fit separately from Precision profiles.

![Refinement saved message in the viewer](screenshots/save-refinement.png)

### Undo refinement

Restore the preceding fit while keeping the saved copy.

![Previous fit restored with Load refined fit available](screenshots/undo-refinement.png)

### Load refinement

Load the refined identity from browser storage.

![Refined identity loaded above the delete control](screenshots/load-refinement.png)

### Delete refinement

Remove the saved refinement without clearing the active view.

![Refined identity after the storage controls disappear](screenshots/delete-refinement.png)

### Check view warning

Ghola pauses when a separate photo fit gives unreliable check views.

![Calibration paused with a warning to confirm the fit and retry](screenshots/check-view-warning.png)

### Retry calibration

Retry returns to the Auto Refine introduction for another capture.

![Auto Refine start screen reopened after the check view warning](screenshots/retry-calibration.png)
