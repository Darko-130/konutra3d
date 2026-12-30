extends SceneTree
## Prints how the imported figure arrives in Godot.


func _init() -> void:
	var figure: Node = load("res://figure.glb").instantiate()
	var skeleton: Skeleton3D = figure.find_children("*", "Skeleton3D")[0]
	var meshes := figure.find_children("*", "MeshInstance3D")
	var mesh: MeshInstance3D
	var garments := {}
	var outside: Array[MeshInstance3D] = []
	for garment: MeshInstance3D in meshes:
		var material: BaseMaterial3D = garment.mesh.surface_get_material(0)
		if material.resource_name == "body":
			mesh = garment
			outside.push_front(garment)
			continue
		if garment.name in ["Sneakers", "Boots", "KneeSocks", "TopHat"]:
			outside.append(garment)
		var texture := material.albedo_texture
		garments[garment.name] = {
			"skin": garment.skin.get_bind_count() if garment.skin else 0,
			"texture": texture.get_width() if texture else 0,
			"transparency": material.transparency,
			"color": material.albedo_color.to_html(false),
			"skeleton": garment.get_node(garment.skeleton) == skeleton,
		}
	var body_textures := []
	var skin := {}
	for surface in mesh.mesh.get_surface_count():
		var body_material: BaseMaterial3D = mesh.mesh.surface_get_material(surface)
		body_textures.append(body_material.albedo_texture.get_width())
		if body_material.normal_enabled:
			var arrays := mesh.mesh.surface_get_arrays(surface)
			skin[body_material.resource_name] = {
				"normal": body_material.normal_texture.get_width(),
				"roughness": body_material.roughness_texture.get_width(),
				"channel": body_material.roughness_texture_channel,
				"factor": body_material.roughness,
				"tangents": arrays[Mesh.ARRAY_TANGENT] != null,
			}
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
	var face := {}
	for index in mesh.mesh.get_blend_shape_count():
		var title: String = mesh.mesh.get_blend_shape_name(index)
		face[title] = {
			"strength": mesh.get_blend_shape_value(index),
			"motion": farthest(mesh.mesh, index),
		}
	var moving := []
	for garment: MeshInstance3D in meshes:
		if garment.mesh.get_blend_shape_count() > 0:
			moving.append(garment.name)
	var rest := measure_all(skeleton, outside)
	var player: AnimationPlayer = figure.find_children("*", "AnimationPlayer")[0]
	var animations := {}
	for title in player.get_animation_list():
		var animation := player.get_animation(title)
		var low := INF
		var high := -INF
		for step in 8:
			pose(skeleton, animation, animation.length * step / 8.0)
			var size := measure_all(skeleton, outside)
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
		"body_textures": body_textures,
		"skin": skin,
		"surfaces": mesh.mesh.get_surface_count(),
		"deviation": rad_to_deg(deviation),
		"height": rest.high.y - rest.low.y,
		"width": rest.high.x - rest.low.x,
		"heel": rest.heel,
		"toes": rest.toes,
		"animations": animations,
		"garments": garments,
		"face": face,
		"moving": moving,
	}))
	figure.free()
	quit()


# How far an expression moves the skin at most.
func farthest(mesh: ArrayMesh, shape: int) -> float:
	var points: PackedVector3Array = mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
	var changed: PackedVector3Array = mesh.surface_get_blend_shape_arrays(0)[shape][Mesh.ARRAY_VERTEX]
	var normalized := mesh.blend_shape_mode == Mesh.BLEND_SHAPE_MODE_NORMALIZED
	var most := 0.0
	for i in points.size():
		most = maxf(most, points[i].distance_to(changed[i]) if normalized else changed[i].length())
	return most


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


# Heel and toes are those of the body, or of what covers the feet.
func measure_all(skeleton: Skeleton3D, meshes: Array[MeshInstance3D]) -> Dictionary:
	var result := measure(skeleton, meshes[0])
	for mesh in meshes.slice(1):
		var other := measure(skeleton, mesh)
		result.low = result.low.min(other.low)
		result.high = result.high.max(other.high)
		result.heel = minf(result.heel, other.heel)
		result.toes = minf(result.toes, other.toes)
	return result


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
