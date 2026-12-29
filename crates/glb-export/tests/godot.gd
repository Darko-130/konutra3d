extends SceneTree
## Prints how the imported figure arrives in Godot.


func _init() -> void:
	var figure: Node = load("res://figure.glb").instantiate()
	var skeleton: Skeleton3D = figure.find_children("*", "Skeleton3D")[0]
	var mesh: MeshInstance3D = figure.find_children("*", "MeshInstance3D")[0]
	var profile := SkeletonProfileHumanoid.new()
	var unknown := []
	var deviation := 0.0
	for bone in skeleton.get_bone_count():
		var index := profile.find_bone(skeleton.get_bone_name(bone))
		if index < 0:
			unknown.append(skeleton.get_bone_name(bone))
			continue
		var expected := Basis()
		while index >= 0:
			expected = profile.get_reference_pose(index).basis * expected
			index = profile.find_bone(profile.get_bone_parent(index))
		var actual := skeleton.get_bone_global_rest(bone).basis.get_rotation_quaternion()
		deviation = maxf(deviation, actual.angle_to(expected.get_rotation_quaternion()))
	var rest := measure(skeleton, mesh)
	var player: AnimationPlayer = figure.find_children("*", "AnimationPlayer")[0]
	var animations := {}
	for title in player.get_animation_list():
		var animation := player.get_animation(title)
		var low := INF
		var high := -INF
		for step in 8:
			pose(skeleton, animation, animation.length * step / 8.0)
			var size := measure(skeleton, mesh)
			low = minf(low, size.low.y)
			high = maxf(high, size.low.y)
		animations[title] = {
			"loops": animation.loop_mode != Animation.LOOP_NONE,
			"length": animation.length,
			"lowest": low,
			"highest": high,
		}
	print("RESULT ", JSON.stringify({
		"skeleton": skeleton.name,
		"unique": skeleton.unique_name_in_owner,
		"bones": skeleton.get_bone_count(),
		"unknown": unknown,
		"surfaces": mesh.mesh.get_surface_count(),
		"deviation": rad_to_deg(deviation),
		"height": rest.high.y - rest.low.y,
		"width": rest.high.x - rest.low.x,
		"heel": rest.heel,
		"toes": rest.toes,
		"animations": animations,
	}))
	figure.free()
	quit()


func pose(skeleton: Skeleton3D, animation: Animation, time: float) -> void:
	for track in animation.get_track_count():
		var bone := skeleton.find_bone(animation.track_get_path(track).get_subname(0))
		match animation.track_get_type(track):
			Animation.TYPE_ROTATION_3D:
				var rotation := animation.rotation_track_interpolate(track, time)
				skeleton.set_bone_pose_rotation(bone, rotation)
			Animation.TYPE_POSITION_3D:
				var position := animation.position_track_interpolate(track, time)
				skeleton.set_bone_pose_position(bone, position * skeleton.motion_scale)


# Deforms the positions by hand; there is no other way without graphics.
func measure(skeleton: Skeleton3D, mesh: MeshInstance3D) -> Dictionary:
	var low := Vector3.INF
	var high := -Vector3.INF
	var heel := INF
	var toes := INF
	var matrices: Array[Transform3D] = []
	for bind in mesh.skin.get_bind_count():
		var bone := skeleton.find_bone(mesh.skin.get_bind_name(bind))
		if bone < 0:
			bone = mesh.skin.get_bind_bone(bind)
		matrices.append(global_pose(skeleton, bone) * mesh.skin.get_bind_pose(bind))
	var body := mesh.mesh.surface_get_arrays(0)
	var points: PackedVector3Array = body[Mesh.ARRAY_VERTEX]
	var bones: PackedInt32Array = body[Mesh.ARRAY_BONES]
	var weights: PackedFloat32Array = body[Mesh.ARRAY_WEIGHTS]
	for i in points.size():
		var point := Vector3.ZERO
		for k in range(i * 4, i * 4 + 4):
			if weights[k] > 0.0:
				point += matrices[bones[k]] * points[i] * weights[k]
		low = low.min(point)
		high = high.max(point)
		if point.z > 0.1:
			toes = minf(toes, point.y)
		else:
			heel = minf(heel, point.y)
	return {"low": low, "high": high, "heel": heel, "toes": toes}


func global_pose(skeleton: Skeleton3D, bone: int) -> Transform3D:
	var result := skeleton.get_bone_pose(bone)
	var parent := skeleton.get_bone_parent(bone)
	while parent >= 0:
		result = skeleton.get_bone_pose(parent) * result
		parent = skeleton.get_bone_parent(parent)
	return result
