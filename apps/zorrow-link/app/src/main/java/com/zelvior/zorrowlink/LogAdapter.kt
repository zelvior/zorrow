package com.zelvior.zorrowlink

import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.recyclerview.widget.RecyclerView

class LogAdapter(private var recyclerView: RecyclerView, private var entries: List<String>) : RecyclerView.Adapter<LogAdapter.VH>() {
    class VH(view: View) : RecyclerView.ViewHolder(view) {
        val tv: TextView = view.findViewById(android.R.id.text1)
    }
    override fun onCreateViewHolder(p: ViewGroup, t: Int) = VH(LayoutInflater.from(p.context).inflate(android.R.layout.simple_list_item_1, p, false))
    override fun onBindViewHolder(h: VH, i: Int) { h.tv.text = entries[i] }
    override fun getItemCount() = entries.size
    fun update(e: List<String>) { entries = e; notifyDataSetChanged() }
    fun scrollToBottom() {
        (recyclerView.layoutManager as? androidx.recyclerview.widget.LinearLayoutManager)?.scrollToPositionWithOffset(entries.size - 1, 0)
    }
}
